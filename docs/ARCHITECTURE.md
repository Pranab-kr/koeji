# Architecture

## Runtime

GPUI renders the dashboard and the non-activating overlay. A separate activation socket brings the existing dashboard forward on a second launch. Closing the dashboard leaves hotkeys, tray actions and the daemon running. Quitting sends the daemon an IPC command. Each local inference stage runs in a separate process. The daemon owns its lifetime and kills the children when a job is cancelled. With caching enabled, worker processes begin loading weights when microphone capture starts. The speech gate runs before audio is sent. Workers create new decoding state for each request. In persistent mode a worker writes `KJ01` when ready. Each request (WAV or JSON) and UTF-8 response has a little-endian u32 byte count. Closing stdin ends the worker. The default idle timeout is five minutes after the last job. Changing the model or hardware preference invalidates the cache. The dashboard asks the daemon to unload idle workers before removing files. Only setup contacts Hugging Face for weights and GitHub for the optional Parakeet runtime. The speech worker checks the runtime file hashes before loading it. Whisper and rewriting use separate GGML backend interfaces (versions 2 and 3 respectively), so each has its own Vulkan implementation.

## Components

| Cargo package | Responsibility |
| --- | --- |
| koeji-core | Session state, audio conversion, provider interfaces, snippet rules, rewrite modes and retention policy |
| koeji-daemon | Rust library owning capture, hotkeys, credentials, storage, delivery and session lifetime |
| koeji-cli | Short-lived CLI for compositor bindings and manual control |
| koeji | GPUI dashboard, tray, process entry point and recording overlay |
| koeji-speech | PCM16 resampling, Whisper and Parakeet transcription |
| koeji-rewrite | GGUF chat formatting and bounded greedy decoding |
| xtask | Windows ZIP and Linux tarball creation |

Windows uses a single local Windows named pipe scoped to the current account SID. The first server instance owns the endpoint. Local programs running as that account can issue commands. Replies contain state, level, simulator and cleanup flags. The dashboard polls when visible and the pill polls during a session. The pill requests no initial focus and intercepts mouse activation.

The daemon owns a CPAL stream, a two-minute mono PCM buffer, and a Windows hotkey. It encodes a 16-bit WAV at the device rate, then makes cancellable provider requests. The daemon assigns session IDs and ignores late results. Audio and transcript text stay out of the control pipe. The Linux daemon uses a mode 0600 Unix socket in a private XDG runtime directory. An exclusive file lock protects socket startup. Desktop shortcuts invoke the same CLI protocol as on Windows.

## Session flow

```text
Idle -> Recording -> Transcribing -> Applying rules -> [Rewriting] -> Delivering
                                                                    |
                                                    Done or Needs attention
```

Allow one active recording. Ignore repeated start or stop commands that do not apply. Cancel stops capture and invalidates outstanding work. Discard late responses by session ID. Keep the last completed text independent of the active recording.

- Capture with CPAL at the device rate. Convert to the provider's accepted format outside the audio callback. Bound the buffer and tell the user when the limit is reached.
- Separate transcription (audio to text) from rewriting (text and profile to text). Each stage selects a local model, Groq, OpenAI, Gemini or a compatible endpoint. Settings store the complete profile together. Tests exercise both stages against a loopback HTTP server.
- Preserve raw text. Match whole phrases longest first in one pass. Protect literal snippet expansions using placeholders and validate their return before substitution. On missing placeholders, timeout or empty rewrite, offer the pre-rewrite text.
- Store one result per session when history is available. Delivery retries reuse it. A database failure must still allow Copy.
- Keep local models optional. Never switch from a local stage to a remote service silently.

## Delivery

| Desktop | Trigger | Delivery |
| --- | --- | --- |
| Windows | Registered global hotkey | Track foreground window, detect elevated (UIPI) targets and known non-editable controls (passwords, desktop/taskbar, chrome buttons, read-only fields), release held modifiers, and send timed `Ctrl+V` (`Ctrl+Shift+V` / `Shift+Insert` for terminals) with serialized clipboard save/restore |
| Hyprland Wayland | Compositor binding invoking `koeji toggle` | Check `hyprctl -j activewindow` (`address`, `class`, `initialClass`, `terminal` tags), use `wl-copy`/`wl-paste` with bounded process-group reads and restore, wait for held modifiers when `/dev/input` is readable, and dispatch shortcuts via `hyprctl` (`send_shortcut`/`sendshortcut`) with `wtype`/`dotool`/`ydotool` fallback and a keyboard-inactive overlay layer-shell pill |
| KDE X11 | Global shortcut or KDE command shortcut | Check active window and `WM_CLASS`, use `xclip`/`xsel` with bounded save/restore and `xdotool` (with modifier keyup cleanup and `dotool`/`ydotool` fallback) with an override-redirect popup |

Capture the target at start and recheck at delivery. If focus moved, the field is known to be unsuitable, or injection is unavailable, offer Copy and Retry. A successful helper exit only means the shortcut was sent. Keep Copy last accessible when insertion cannot be verified. Never auto-retry an uncertain paste.

For clipboard paste, preserve supported prior content and restore it only after the target has had time to read it and the clipboard still belongs to this operation. Explicit Copy leaves the transcript on the clipboard. Test terminal shortcuts separately. Do not erase the user's system clipboard when clearing app history.

## Data lifecycle

Koeji stores completed sessions as SQLite rows with a unique ID, UTC creation time, duration, transcription model, optional cleanup model, cleanup failure flag, raw text, final text and final word count. The daemon writes once per completed session. Copy and Retry never insert rows. Search reads both text fields directly and uses case-insensitive literal matching. Settings have their own table.

The dashboard and daemon open the same per-user database with a versioned migration. SQLite data_version detects changes from the other process. The simulator has a separate database. The daemon reads the latest retained row for Copy last, with an in-memory fallback when saving fails. The dashboard uses local dates for the Monday-to-Sunday heatmap. Expiry runs on open, hourly in the daemon and when changing retention.

- Keep audio in memory only by default. Store credentials in the OS credential store and exclude audio, transcript content and keys from logs.
- Default retention is 30 days. Use UTC for expiry and local calendar days for heatmap grouping.
- Settings → Clear all history requires confirmation. Remove transcript records and search entries together, invalidate cached results and Copy last, and refresh the graph. Keep snippets, settings and credentials.
- Derive activity from retained text rows. The default graph therefore has at most 30 days of history. Longer-lived anonymous totals would require a separate retention decision.
