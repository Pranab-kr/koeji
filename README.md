# Koeji

Koeji is a lightweight, fast Rust desktop voice dictation app for **Windows** with a **[Linux preview](docs/LINUX.md)** (Hyprland Wayland & KDE X11). Press a global shortcut, speak, and Koeji transcribes, cleans up, formats spoken lists, and pastes into your active app — fully **offline on-device** or with **cloud providers** (Groq, OpenAI, Gemini, or any OpenAI-compatible endpoint).

## Download and get started

[Download Koeji beta 2 for Windows x64](https://github.com/Pranab-kr/koeji/releases/download/v0.1.0-beta.2/koeji-0.1.0-beta.2-windows-x86_64.zip) ? [Release notes and checksum](https://github.com/Pranab-kr/koeji/releases/tag/v0.1.0-beta.2) ? [Linux build and setup](docs/LINUX.md)

Quit the previous version from the tray and stop any standalone daemon. Extract the ZIP into a new folder and run **koeji.exe**. The unsigned Windows build requires WebView2. The dashboard, background service and CLI now ship in one executable.

1. Open **Settings → Transcription**. Select **Local** and a speech model, or choose a cloud provider and paste a key. Compatible providers need a trusted full endpoint first. Choose a cloud model from the catalog or enter its ID manually.
2. Choose **Rewrite** if you want edited output. Click **Set up & save** for new local models or **Save changes** for existing ones. The in-app installer is in the current source build. The linked beta 2 release still uses the manual helper below.
3. Focus an editor and press **Ctrl+Alt+K** on Windows or X11 to start and stop. Record your own shortcut in **Settings → Recording**. On Wayland, use the manual shortcut guide under **Settings → Recording** to copy a binding for your compositor. Click × to cancel or ✓ to finish.
4. Close the dashboard to keep dictating. Reopen it from the tray or launch Koeji again. **Quit Koeji** stops the daemon. The recording overlay runs temporarily from the same executable.

Run `koeji --simulate` with the app closed to try the interface without a microphone or a key. Use `koeji --daemon` only for a standalone background service without the dashboard.

## Features

- **Independent speech & rewrite stages** — mix local and cloud freely (e.g., local Parakeet + local OpenWhispr, Groq Whisper + local OpenWhispr, or Groq + Gemini).
- **Offline CPU inference** — Whisper Base (148 MB) or Parakeet TDT 0.6B v3 (672 MB) for transcription, plus OpenWhispr 0.8B (default), Qwen 3.5 0.8B, or SpeakoFlow Mini 0.8B for rewriting. Models unload immediately after each request.
- **Smart cleanup & list formatting** — removes fillers (`uh`, `um`), repeats, and false starts; resolves self-corrections; automatically formats spoken enumerations (`first one is ..., second one is ..., third one is ...`, `step one ..., step two ...`) into numbered lists (`1.`, `2.`, `3.`) for both local and cloud providers.
- **Snippets & dictionary rules** — deterministic phrase replacements with literal multiline snippet protection during AI cleanup.
- **Compact floating pill & Tauri dashboard** — borderless recording overlay that auto-dismisses ~1.5s after paste, plus searchable local SQLite history with configurable retention and a 52-week activity heatmap.
- **Speech detection** ? the meter follows detected speech. Recordings with no detected speech stop before transcription and paste.
- **Linux setup** ? copy a Wayland binding from Settings, install missing clipboard or input tools with your package manager and click **Refresh**. Koeji leaves compositor configuration untouched.
- **Safe delivery & recovery** — audio stays in memory only (never written to disk). If focus changed before paste, use **Copy**, **Retry**, or **Copy last** from the tray/CLI without re-recording.

---

## Local Models & Offline Dictation

On Windows x64 and Linux x86_64, choose **Local** in **Settings → Transcription** or **Settings → Rewrite**. Raw skips rewriting. Choose Clean for OpenWhispr or SpeakoFlow, or use Qwen for editable prompts. For fully offline dictation, use local transcription with Raw or a local rewrite model.

The first save downloads the required Python runtime, inference packages and selected weights. Setup needs internet access to PyPI, GitHub, Hugging Face and, for rewriting, the llama-cpp-python CPU wheel index. Progress appears in Settings. If installation fails, the previous profile stays active. Resolve the displayed issue and click **Retry**. Existing verified files are reused. Save again to check or repair an installation.

New models and the virtual environment live under `%LOCALAPPDATA%\Koeji\local` on Windows or `$XDG_DATA_HOME/koeji/local` (usually `~/.local/share/koeji/local`) on Linux. An absolute `KOEJI_LOCAL_DIR` overrides this. Existing portable `local/venv` folders are detected automatically.

For optional manual setup or beta 2, install Python 3 and [uv](https://docs.astral.sh/uv/) and run one of these commands (use `python3` on Linux).

- `py scripts/setup-local.py whisper` — Whisper Base (148 MB, multilingual speech)
- `py scripts/setup-local.py parakeet` — Parakeet TDT 0.6B v3 INT8 (672 MB, fast speech)
- `py scripts/setup-local.py rewrite` — OpenWhispr Text Edit 0.8B (529 MB, default Clean rewriter)
- `py scripts/setup-local.py parakeet rewrite` — install both Parakeet and OpenWhispr in one step
- `py scripts/setup-local.py qwen` — Qwen 3.5 0.8B (533 MB, supports editable Clean, Structured, and Custom prompts)
- `py scripts/setup-local.py speakoflow` — SpeakoFlow Mini 0.8B (542 MB, alternative Clean rewriter)

| Local model | Role | Size | Notes |
| --- | --- | ---: | --- |
| Parakeet TDT v3 | Speech | 672 MB | Fast, accurate local speech recognition |
| Whisper Base | Speech | 148 MB | Lightweight multilingual speech recognition |
| [OpenWhispr Text Edit 0.8B](https://huggingface.co/OpenWhispr/openwhispr-text-edit-0.8b-GGUF) | Rewrite | 529 MB | Default for Clean mode (cleanup + list formatting) |
| [Qwen 3.5 0.8B](https://huggingface.co/unsloth/Qwen3.5-0.8B-GGUF) | Rewrite | 533 MB | Clean, Structured, and Custom with editable prompts |
| [SpeakoFlow Mini 0.8B](https://huggingface.co/SpeakoFlow/speakoflow-mini) | Rewrite | 542 MB | Alternative English Clean rewriter |

The manual helper defaults to `local/` or accepts `--root <DIR>` with `KOEJI_LOCAL_DIR=<DIR>`. Both setup paths verify model SHA-256 checksums. Local stages never require an API key and never fall back to cloud.

### Run local dictation

```powershell
# Parakeet + OpenWhispr Clean (recommended)
.\koeji.exe --local parakeet --clean

# Whisper Base + OpenWhispr Clean
.\koeji.exe --local whisper --clean

# Switch local rewriter (openwhispr | qwen | speakoflow)
.\koeji.exe --local parakeet --rewriter qwen

# Raw transcription only (no rewrite)
.\koeji.exe --local parakeet
```

To run the automated Windows microphone-to-editor smoke test (close any running daemon first):

```powershell
py scripts/local-smoke.py --speak
```

---

## Cloud Providers & Rewrite Modes

Open the dashboard (**Settings → Transcription and rewrite**) to configure **Audio** and **Text** providers independently, pick a rewrite mode (**Raw**, **Clean**, **Structured**, or **Custom**), and click **Save changes**.

> **Note:** On a brand-new profile without saved settings, `--clean` defaults to **Groq** for Audio and **Local / OpenWhispr** for Text. To use a cloud LLM for rewriting too, select **Groq**, **OpenAI**, **Gemini**, or **Compatible** under **Settings → Rewrite** and save.

Store API keys once per service in the OS credential store (Windows Credential Manager / Linux kernel keyring) using `koeji --set-key NAME` (omit `NAME` for Groq). Non-empty environment variables override saved keys:

| Service (`NAME`) | Environment variable | Used for |
| --- | --- | --- |
| `Groq` | `GROQ_API_KEY` | Audio and/or Text |
| `OpenAI` | `OPENAI_API_KEY` | Audio and/or Text |
| `Gemini` | `GEMINI_API_KEY` | Audio (inline WAV up to 14.9 MB) and/or Text |
| `Audio` | `AUDIO_API_KEY` | OpenAI-compatible transcription endpoint |
| `Rewrite` | `REWRITE_API_KEY` | OpenAI-compatible chat endpoint |

Compatible endpoints accept a full URL per stage (HTTPS, or `http://` on loopback only).

---

## Build from Source

Requires stable Rust (edition 2024), Node.js 24 and npm. Cargo builds the React frontend with esbuild and Tauri embeds it into the executable. On Windows, install Visual Studio C++ Build Tools and the Windows SDK. Build and test the workspace:

```powershell
npm ci --prefix crates/ui
npm test --prefix crates/ui
cargo build --locked --workspace
cargo test --locked --workspace
```

For release binaries and packaging:

```powershell
cargo build --release --locked --workspace
py scripts/build-windows.py
```

---

## CLI & Daemon Reference

### Daemon flags (`koeji`)

| Flag | Effect |
| --- | --- |
| `--local whisper\|parakeet` | Lock both stages on-device (ignores saved cloud settings until restart) |
| `--clean` | Start in Clean mode (with `--local`, defaults to OpenWhispr) |
| `--rewriter openwhispr\|qwen\|speakoflow` | Pick the local Clean rewriter (requires `--local`) |
| `--hotkey Ctrl+Shift+J` | Override Windows global shortcut at startup (default: `Ctrl+Alt+K`) |
| `--mic "NAME"` / `--list-mics` | Select a specific input device or list available microphones |
| `--model ID` / `--clean-model ID` | Override the speech or rewrite model ID |
| `--set-key [NAME]` | Save an API key securely to the OS credential store |
| `--simulate` | Run offline with a fixed sample transcript and isolated simulator DB |

### Control CLI (`koeji`)

```sh
koeji status       # Print current state (Idle, Recording, Transcribing, Cleaning, ...)
koeji toggle       # Start or stop dictation
koeji start        # Start dictation
koeji stop         # Stop and submit dictation
koeji cancel       # Cancel recording or dismiss the pill
koeji copy-last    # Copy the last transcript to the clipboard
koeji retry        # Re-paste the last transcript into the focused field
koeji quit         # Shut down the daemon
```

### Snippets & dictionary rules

Edit a copy of [docs/rules.example.json](docs/rules.example.json) or manage rules in **Vocabulary**:

```sh
koeji rules preview docs/rules.example.json "co jee, my sign off"
koeji rules show
koeji rules import docs/rules.example.json
```

Triggers are case-insensitive whole-phrase matches (longest match wins). Dictionary replacements can be edited by the rewriter; literal snippets (including multiline signatures) are placeholder-protected during cleanup.

---

## History & Privacy

- Audio is buffered in RAM only and discarded immediately after transcription.
- Retained raw and final transcripts are stored in an unencrypted local SQLite database (`%LOCALAPPDATA%\Koeji\history.sqlite3` on Windows, `$XDG_DATA_HOME/koeji/history.sqlite3` on Linux) for **30 days** by default (configurable to 7, 30, 90, or 365 days).
- **History → Clear history** permanently erases stored transcripts, activity counts, and `Copy last` while preserving settings, snippets, credentials, and local models.

## Documentation

- [Release & recovery guide](RELEASE.md)
- [Linux setup (Hyprland & KDE X11)](docs/LINUX.md)
- [Product brief](docs/PRODUCT.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Development roadmap](docs/ROADMAP.md)
- [Testing & verification log](docs/TESTING.md)
