# Koeji

Koeji is a lightweight Rust dictation app for Windows with a [Linux preview for Hyprland and KDE X11](docs/LINUX.md). Press a shortcut, speak, and get text in the active app. If the cursor was in the wrong place, recover the transcript without recording again.

**Phase 4 — Snippets and rewrite profiles in progress.** Raw sends the recording to Groq for transcription. Clean additionally sends the text to Groq for punctuation, filler removal and self-corrections. Audio stays in memory locally. Koeji stores both versions of the text for **30 days** by default.

## Dashboard

Click the tray icon or run `.\target\debug\koeji-ui.exe`. In History, type to search raw and final text, press Escape to reset, and use Copy raw, Copy final or Delete on a result. Hover over a heatmap square for its local date and word count. Only retained final text contributes to the 52-week graph.

In Settings, cycle the microphone, shortcut, Groq models and rewrite mode. Restart the daemon after changing the shortcut. Other changes apply to the next recording. Command-line flags override saved defaults at startup.

Choose 7, 30, 90 or 365 days of retention. Confirming a shorter period immediately deletes older rows. **Clear all history** removes all retained text, activity and Copy last after confirmation. Settings, the Groq credential and the system clipboard are preserved.

The local SQLite database at `%LOCALAPPDATA%\Koeji\history.sqlite3` contains unencrypted text. The simulator uses a separate database and settings. Copy last survives daemon restarts while a retained transcript exists.

## Run on Windows

Use stable Rust with the MSVC toolchain, Visual Studio C++ Build Tools and the Windows SDK. Build all binaries together so the daemon can find the GPUI overlay beside it.

```powershell
cargo build --locked --workspace
.\target\debug\koeji-daemon.exe --set-key
.\target\debug\koeji-daemon.exe
```

Run `--set-key` only for initial setup or rotation. It prompts without echo and stores the key in Windows Credential Manager. A nonempty `GROQ_API_KEY` environment variable overrides the saved key.

Focus a blank editor. Press **Ctrl+Alt+K** once to start. Wait for the level bars, speak, and press again to stop and transcribe. Recording automatically stops and submits at two minutes. **×** cancels the recording or dismisses the result. Cancellation during processing suppresses delivery but cannot recall data already sent.

On Windows, Koeji checks the window and focused control, then uses the native caret or Windows accessibility information to detect an editor. It normally sends Ctrl+V. If the clipboard contains history metadata, rich formats or files, or is busy, Koeji sends Unicode keyboard events instead. **Paste sent** means Windows accepted the input. Verify the result before using **Retry** in the desired field. **Copy** explicitly replaces the clipboard. Right-click the Koeji tray icon for **Copy last** after dismissal. If cleanup fails, Copy and Retry use the raw transcript.

| Daemon option | Effect |
| --- | --- |
| `--clean` | Enable cleanup. Raw is the default. |
| `--model ID` | Override `whisper-large-v3-turbo`. |
| `--clean-model ID` | Override `openai/gpt-oss-20b` when Clean is enabled. |
| `--list-mics` | List input device names and exit. |
| `--mic "NAME"` | Select an exact device name instead of the system default. |
| `--simulate` | Use a fixed sample and manual delivery without microphone or cloud access. |

Change the shortcut at startup with `koeji-daemon.exe --hotkey Ctrl+Shift+J`. Combine Ctrl, Alt or Shift with one letter or digit.

From a second PowerShell window, open the optional dashboard or control the running daemon.

```powershell
.\target\debug\koeji-ui.exe
.\target\debug\koeji.exe status
.\target\debug\koeji.exe toggle
.\target\debug\koeji.exe cancel
.\target\debug\koeji.exe quit
```

The CLI also accepts `start`, `stop`, `copy-last` and `retry`. Only use Retry with the desired target focused. Closing the dashboard leaves the daemon running. See the [Windows smoke test](docs/TESTING.md#phase-0-simulator) for verification.

## Project guide

- [Product brief](docs/PRODUCT.md) defines what a successful dictation feels like and what stays out of scope.
- [Development roadmap](docs/ROADMAP.md) lists ordered tasks and a demonstration for each phase.
- [Architecture](docs/ARCHITECTURE.md) describes proposed Rust components, data flow and desktop integrations.
- [Test plan](docs/TESTING.md) covers failure recovery, platform checks and memory measurements.

The Linux preview has passed a cross-target compile check. See [Linux setup](docs/LINUX.md) for dependencies, desktop shortcuts and remaining limitations.

## Snippets and dictionary rules

Edit a copy of [the example](docs/rules.example.json). Preview works offline and leaves settings unchanged.

```sh
koeji rules preview docs/rules.example.json "co jee, my sign off"
koeji rules show
koeji rules import docs/rules.example.json
```

Import replaces all rules for the next recording. Import an empty array (`[]`) to clear them. Triggers ignore case and repeated spaces. The longest whole phrase wins at each position. Replacements run once. Raw applies both types locally. Clean sends dictionary corrections to Groq and substitutes placeholders for literal snippets. If placeholder validation fails, Koeji uses the expanded text before cleanup. History keeps the original transcript separately.
