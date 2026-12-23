# Koeji

Koeji is a lightweight Rust dictation app for Windows with a [Linux preview for Hyprland and KDE X11](docs/LINUX.md). Press a shortcut, speak, and get text in the active app. If the cursor was in the wrong place, recover the transcript without recording again.

**Phase 6 release candidate.** See the [installation and recovery guide](RELEASE.md). Choose local or remote processing independently for speech and rewriting. Raw skips the rewrite stage. Audio stays in memory locally. Koeji stores both versions of the text for **30 days** by default.

## Dashboard

Click the tray icon or run `.\target\debug\koeji-ui.exe`. In History, type to search raw and final text, press Escape to reset, and use Copy raw, Copy final or Delete on a result. Hover over a heatmap square for its local date and word count. Only retained final text contributes to the 52-week graph.

In Settings, choose a microphone, shortcut, transcription provider and rewrite mode. Restart the daemon after changing the shortcut. Other changes apply to the next recording. Command-line flags override saved defaults at startup.

Choose 7, 30, 90 or 365 days of retention. Confirming a shorter period immediately deletes older rows. **Clear all history** removes all retained text, activity and Copy last after confirmation. Settings, credentials and phrase rules and the system clipboard are preserved.

The local SQLite database at `%LOCALAPPDATA%\Koeji\history.sqlite3` contains unencrypted text. The simulator uses a separate database and settings. Copy last survives daemon restarts while a retained transcript exists.

## Local dictation preview

The regular build requires no Python or model downloads. For local inference install Python 3 and [uv](https://docs.astral.sh/uv/), then run one setup command from the repository root. On Linux replace `py` with `python3`.

- `py scripts/setup-local.py whisper` installs Whisper Base (148 MB) for speech.
- `py scripts/setup-local.py parakeet` installs Parakeet TDT 0.6B v3 INT8 (672 MB) for speech.
- Append `rewrite` to either command to install OpenWhispr (529 MB), the default for Clean, or run `py scripts/setup-local.py rewrite` separately.
- Install Qwen for Structured or Custom with `py scripts/setup-local.py qwen`. SpeakoFlow is available via `py scripts/setup-local.py speakoflow`.

| Local model | Download | Supported modes |
| --- | ---: | --- |
| [Qwen 3.5 0.8B](https://huggingface.co/unsloth/Qwen3.5-0.8B-GGUF) | 533 MB | Clean, Structured and Custom with editable prompts |
| [OpenWhispr Text Edit](https://huggingface.co/OpenWhispr/openwhispr-text-edit-0.8b-GGUF) | 529 MB | English Clean with fixed instructions |
| [SpeakoFlow Mini](https://huggingface.co/SpeakoFlow/speakoflow-mini) | 542 MB | English Clean with its published prompt |

In Settings select **Clean**, then **Text / Local**, choose a model and save. Switching to Structured or Custom selects Qwen. Existing Qwen 2.5 local profiles upgrade to Qwen 3.5 when loaded. Run `py scripts/setup-local.py qwen` once to install the new file. The old file is left on disk. The setup script verifies SpeakoFlow's published prompt and saves it beside the weights for offline use.

Setup downloads the CPU runtime and selected weights, verifies model SHA-256 checksums and keeps them under the ignored `local/` directory. The daemon finds this directory for normal Cargo builds. For installed binaries, use setup's `--root` option and set `KOEJI_LOCAL_DIR` to that same absolute, user-controlled directory before launching the daemon. It contains an executable Python environment.

In Settings choose **Audio / Local**, pick Whisper or Parakeet, then select **Raw** for transcription only. For offline editing choose Clean, Structured or Custom and also select **Text / Local**. Click **Save profile**. Verify both choices before recording. Selecting a cloud text provider still sends the masked transcript to it. No local stage requires a key or falls back to cloud. A missing speech model stops recording. A rewrite failure leaves the expanded text available for recovery.

Each stage starts a fresh CPU process with a three-minute timeout. Input travels over stdin and the process exits after the result, releasing model memory immediately. This trades repeated startup time for low idle memory. Small models can omit words, so review rewritten text against History. See the [measurements](docs/TESTING.md#phase-5-local-preview).

### Try local dictation

After building the workspace and installing models, close any running Koeji daemon. From the project root run

```powershell
.\target\debug\koeji-daemon.exe --local parakeet --clean
```

Focus an editor and press the configured shortcut (Ctrl+Alt+K by default) to start and stop. Replace `parakeet` with `whisper` for Whisper Base or omit `--clean` for Raw. The local flag locks both stages for this process, ignores saved model and prompt choices, and leaves saved settings untouched. With `--local`, the flag `--clean` selects OpenWhispr. Replace it with `--rewriter qwen` or `--rewriter speakoflow` to change models. Clean falls back to the expanded transcript if certain English deadline or negation words change. This check cannot catch every change of meaning.

For a guided Windows test with a temporary editor, run `py scripts/local-smoke.py --speak` instead. It plays speech through your speakers and records through the default microphone. Leave the editor focused. Omit `--speak` to read the displayed sentence yourself. See [test instructions](docs/TESTING.md#local-desktop-test) for Linux and network isolation.

## Providers and rewrite profiles

In Settings, choose an audio provider and model. Raw skips rewriting. Clean removes filler and false starts. Structured organizes steps or notes. Custom uses your instructions. OpenWhispr and SpeakoFlow use fixed instructions. Other rewriters support editable prompts. Choose the text provider independently and click **Save profile**. Switching providers resets that stage's draft model and URL. For example, select Groq for audio, Structured for rewrite and Gemini for text.

Use `koeji-daemon --set-key NAME` once per service. Omit NAME for Groq. Environment variables override the OS credential store.

| NAME | Environment variable | Used for |
| --- | --- | --- |
| Groq | `GROQ_API_KEY` | Either stage |
| OpenAI | `OPENAI_API_KEY` | Either stage |
| Gemini | `GEMINI_API_KEY` | Either stage, inline WAV up to 14,900,000 bytes |
| Audio | `AUDIO_API_KEY` | Compatible transcription only |
| Rewrite | `REWRITE_API_KEY` | Compatible chat only |

Compatible accepts a full OpenAI-compatible URL per stage, such as `https://example.org/v1/audio/transcriptions` or `https://example.org/v1/chat/completions`. HTTP is allowed only on loopback. A configured compatible key follows its stage when you change servers. Use trusted servers and rotate the key before switching. Without a key, compatible requests omit authentication. Keep secrets out of URLs and prompts. Profiles and rules are stored as plain text. If the saved settings database cannot open, the daemon stops before recording to avoid sending audio to an unintended provider.

Under **Snippets and dictionary**, select a kind, enter a trigger and replacement, and check the live preview. Enter adds lines in replacements and prompts. Use Backspace, Clear or Ctrl+V to edit. Add rule saves a new entry. Edit loads an existing entry for Update rule. The CLI below uses the same rules in the regular database.

## Run on Windows

Use stable Rust with the MSVC toolchain, Visual Studio C++ Build Tools and the Windows SDK. Build all binaries together so the daemon can find the GPUI overlay beside it.

```powershell
cargo build --locked --workspace
.\target\debug\koeji-daemon.exe --set-key
.\target\debug\koeji-daemon.exe
```

Run `--set-key` only for initial setup or rotation. It prompts without echo and stores the key in Windows Credential Manager. A nonempty `GROQ_API_KEY` environment variable overrides the saved key.

Focus a blank editor. Press **Ctrl+Alt+K** once to start. Wait for the level bars, speak, and press again to stop and transcribe. Recording automatically stops and submits at two minutes. **×** cancels the recording or dismisses the result. Cancellation during processing suppresses delivery but cannot recall data already sent.

On Windows, Koeji checks the window and focused control, then uses the native caret or Windows accessibility information to detect an editor. It normally sends Ctrl+V. If the clipboard contains history metadata, rich formats or files, or is busy, Koeji sends Unicode keyboard events instead. **Paste sent** means Windows accepted the input. Verify the result before using **Retry** in the desired field. **Copy** explicitly replaces the clipboard. Right-click the Koeji tray icon for **Copy last** after dismissal. If cleanup fails, Copy and Retry use the expanded transcript before rewriting.

| Daemon option | Effect |
| --- | --- |
| `--clean` | Enable cleanup. New profiles use local OpenWhispr. Saved provider choices are respected. Raw remains the startup default. |
| `--model ID` | Override the selected speech model. |
| `--clean-model ID` | Override the selected rewrite model. |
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

Import replaces all rules for the next recording. Import an empty array (`[]`) to clear them. Triggers ignore case and repeated spaces. The longest whole phrase wins at each position. Replacements run once. Raw applies both types locally. Rewriting sends dictionary corrections to the selected text provider and substitutes placeholders for literal snippets. If placeholder validation fails, Koeji uses the expanded text before cleanup. History keeps the original transcript separately.
