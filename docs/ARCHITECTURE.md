# Proposed architecture

## Decisions and experiments

Windows first, Groq for both cloud stages, a 30-day history default and Clear all in Settings are confirmed. Rust is the implementation direction. GPUI is the preferred UI candidate. Verify focus, startup time and memory on real desktops before committing to platform-specific window APIs.

## Components

| Cargo package | Responsibility |
| --- | --- |
| koeji-core | Session state, audio conversion, provider interfaces, snippet rules, rewrite modes and retention policy |
| koeji-daemon | Single per-user process owning capture, hotkeys, credentials, storage, delivery and session lifetime |
| koeji | Short-lived CLI for compositor bindings and manual control |
| koeji-ui | GPUI recording pill and dashboard, opened on demand |

Use a per-user named pipe on Windows and a user-restricted Unix socket on Linux. Send commands and session events with an ID. Keep provider keys and microphone buffers out of UI events. Limit audio-level updates to visible recording time.

## Session flow

```text
Idle -> Recording -> Transcribing -> Applying rules -> [Rewriting] -> Delivering
                                                                    |
                                                    Done or Needs attention
```

Allow one active recording. Ignore repeated start or stop commands that do not apply. Cancel stops capture and invalidates outstanding work. Discard late responses by session ID. Keep the last completed text independent of the active recording.

- Capture with a candidate such as cpal at the device rate. Convert to the provider's accepted format outside the audio callback. Bound the buffer and tell the user when the limit is reached.
- Separate transcription (audio to text) from rewriting (text and profile to text). Start with two Groq adapters. Use mock transports for tests. Validate models and request formats during implementation.
- Preserve raw text. Match whole phrases longest first in one pass. Protect literal snippet expansions using placeholders and validate their return before substitution. On missing placeholders, timeout or empty rewrite, offer the pre-rewrite text.
- Store one result per session when history is available. Delivery retries reuse it. A database failure must still allow Copy.
- Keep local models optional. Never switch from a local stage to a remote service silently.

## Delivery

| Desktop | Trigger candidate | Delivery experiment |
| --- | --- | --- |
| Windows | Registered global hotkey | Check foreground window and editable focus where available, then send paste via SendInput |
| Hyprland Wayland | Compositor binding invoking koeji toggle | Check active window where possible, test a compositor-supported helper such as wtype |
| KDE X11 | X11 shortcut grab or desktop binding | Check active window and test paste via an X11 helper such as xdotool |

Capture the target at start and recheck at delivery. If focus moved, the field is known to be unsuitable, or injection is unavailable, offer Copy and Retry. A successful helper exit only means the shortcut was sent. Keep Copy last accessible when insertion cannot be verified. Never auto-retry an uncertain paste.

For clipboard paste, preserve supported prior content and restore it only after the target has had time to read it and the clipboard still belongs to this operation. Explicit Copy leaves the transcript on the clipboard. Test terminal shortcuts separately. Do not erase the user's system clipboard when clearing app history.

## Data lifecycle

Proposed SQLite records include session ID, UTC creation time, duration, transcription provider and model, rewrite provider and model, mode, raw text, final text and final word count. Index creation time and keep search data synchronized with deletion. Store snippets and preferences separately.

- Keep audio in memory only by default. Store credentials in the OS credential store and exclude audio, transcript content and keys from logs.
- Default retention is 30 days. Apply the cutoff at startup, daily and when retention changes. Use UTC for expiry and local calendar days for heatmap grouping.
- Settings → Clear all history requires confirmation. Remove transcript records and search entries together, invalidate cached results and Copy last, and refresh the graph. Keep snippets, settings and credentials.
- Derive activity from retained text rows. The default graph therefore has at most 30 days of history. Longer-lived anonymous totals would require a separate retention decision.
