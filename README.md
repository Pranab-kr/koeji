# Koeji

Koeji is a lightweight, fast Rust desktop voice dictation app for **Windows** with a **[Linux preview](docs/LINUX.md)** (Hyprland Wayland & KDE X11). Press a global shortcut, speak, and Koeji transcribes, cleans up, formats spoken lists, and pastes into your active app — fully **offline on-device** or with **cloud providers** (Groq, OpenAI, Gemini, or any OpenAI-compatible endpoint).

> **Beta release (`v0.1.0-beta.1`)** — Prebuilt Windows x64 and Arch Linux `x86_64` packages are available on the [GitHub Releases](https://github.com/Pranab-kr/koeji/releases) page. See [RELEASE.md](RELEASE.md) for verification checksums and recovery notes.

## Features

- **Independent speech & rewrite stages** — mix local and cloud freely (e.g., local Parakeet + local OpenWhispr, Groq Whisper + local OpenWhispr, or Groq + Gemini).
- **Offline CPU inference** — Whisper Base (148 MB) or Parakeet TDT 0.6B v3 (672 MB) for transcription, plus OpenWhispr 0.8B (default), Qwen 3.5 0.8B, or SpeakoFlow Mini 0.8B for rewriting. Models unload immediately after each request so idle RAM stays under ~20 MiB.
- **Smart cleanup & list formatting** — removes fillers (`uh`, `um`), repeats, and false starts; resolves self-corrections; automatically formats spoken enumerations (`first one is ..., second one is ..., third one is ...`, `step one ..., step two ...`) into numbered lists (`1.`, `2.`, `3.`) for both local and cloud providers.
- **Snippets & dictionary rules** — deterministic phrase replacements with literal multiline snippet protection during AI cleanup.
- **Compact floating pill & GPUI dashboard** — borderless recording overlay that auto-dismisses ~1.5s after paste, plus searchable 30-day local SQLite history and a 52-week activity heatmap.
- **Safe delivery & recovery** — audio stays in memory only (never written to disk). If focus changed before paste, use **Copy**, **Retry**, or **Copy last** from the tray/CLI without re-recording.

---

## Quick Start (Prebuilt Beta Binaries)

Download the latest release from [GitHub Releases](https://github.com/Pranab-kr/koeji/releases) and verify its `SHA256SUMS`.

### Windows x64

1. Extract `koeji-0.1.0-2-windows-x86_64.zip` into a writable folder and open PowerShell in that folder.
2. **Option A — Fully offline (recommended for local testing):** install Python 3 + [uv](https://docs.astral.sh/uv/), download the local models once, and launch:
   ```powershell
   py scripts/setup-local.py parakeet rewrite
   .\koeji-daemon.exe --local parakeet --clean
   ```
3. **Option B — Cloud transcription (Groq):**
   ```powershell
   .\koeji-daemon.exe --set-key Groq
   .\koeji-daemon.exe
   ```
4. Focus any editor (e.g. Notepad), press **`Ctrl+Alt+K`**, speak, and press **`Ctrl+Alt+K`** again to transcribe and paste.

### Arch Linux `x86_64`

```sh
sudo pacman -U ./koeji-0.1.0-2-x86_64.pkg.tar.zst
export KOEJI_LOCAL_DIR="$HOME/.local/share/koeji/local"
python3 /usr/share/doc/koeji/scripts/setup-local.py parakeet rewrite --root "$KOEJI_LOCAL_DIR"
koeji-daemon --local parakeet --clean
```

Bind `koeji toggle` to a compositor shortcut and install clipboard helpers using the [Linux setup guide](docs/LINUX.md).

---

## Checking the Desktop Interface (Dashboard & Pill)

### From a prebuilt Windows folder

```powershell
# Open the GPUI desktop dashboard (History, Heatmap, Settings, Snippets)
.\koeji-ui.exe

# Or test the floating pill + dashboard offline without a mic or API key:
.\koeji-daemon.exe --simulate
```

In a second PowerShell window while the daemon is running:

```powershell
.\koeji-ui.exe            # Open the desktop dashboard
.\koeji.exe toggle        # Show / toggle the floating dictation pill
.\koeji.exe status        # Check current daemon state
.\koeji.exe quit          # Stop the daemon cleanly
```

### From a source checkout (`target\debug`)

```powershell
# Terminal 1 — start daemon (local offline or --simulate)
.\target\debug\koeji-daemon.exe --local parakeet --clean
# or: .\target\debug\koeji-daemon.exe --simulate

# Terminal 2 — open desktop dashboard or control the pill
.\target\debug\koeji-ui.exe
.\target\debug\koeji.exe toggle
.\target\debug\koeji.exe quit
```

On Windows you can also click the **Koeji tray icon** to open the dashboard or right-click it for **Copy last**. Closing the dashboard keeps the daemon running in the background.

---

## Local Models & Offline Dictation

The regular binary requires no Python or model downloads. To enable on-device inference, install Python 3 and [uv](https://docs.astral.sh/uv/), then run `scripts/setup-local.py` (use `python3` on Linux):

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

Setup verifies SHA-256 checksums and installs weights under `local/` (or `--root <DIR>` with `KOEJI_LOCAL_DIR=<DIR>` for system-installed binaries). Local stages never require an API key and never fall back to cloud.

### Run local dictation

```powershell
# Parakeet + OpenWhispr Clean (recommended)
.\koeji-daemon.exe --local parakeet --clean

# Whisper Base + OpenWhispr Clean
.\koeji-daemon.exe --local whisper --clean

# Switch local rewriter (openwhispr | qwen | speakoflow)
.\koeji-daemon.exe --local parakeet --rewriter qwen

# Raw transcription only (no rewrite)
.\koeji-daemon.exe --local parakeet
```

To run the automated Windows microphone-to-editor smoke test (close any running daemon first):

```powershell
py scripts/local-smoke.py --speak
```

---

## Cloud Providers & Rewrite Modes

Open the dashboard (**Settings → Transcription and rewrite**) to configure **Audio** and **Text** providers independently, pick a rewrite mode (**Raw**, **Clean**, **Structured**, or **Custom**), and click **Save profile**.

> **Note:** On a brand-new profile without saved settings, `--clean` defaults to **Groq** for Audio and **Local / OpenWhispr** for Text. To use a cloud LLM for rewriting too, select **Groq**, **OpenAI**, **Gemini**, or **Compatible** under **Settings → Clean → Text** and save.

Store API keys once per service in the OS credential store (Windows Credential Manager / Linux kernel keyring) using `koeji-daemon --set-key NAME` (omit `NAME` for Groq). Non-empty environment variables override saved keys:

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

Requires stable Rust (edition 2024). On Windows, install Visual Studio C++ Build Tools and the Windows SDK. Always build the full workspace so `koeji-daemon` can launch `koeji-ui` beside it:

```powershell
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

### Daemon flags (`koeji-daemon`)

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

Edit a copy of [docs/rules.example.json](docs/rules.example.json) or manage rules in **Dashboard → Settings → Snippets and dictionary**:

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
- **Settings → Local history → Clear all history** permanently erases stored transcripts, activity counts, and `Copy last` while preserving settings, snippets, credentials, and local models.

## Documentation

- [Release & recovery guide](RELEASE.md)
- [Linux setup (Hyprland & KDE X11)](docs/LINUX.md)
- [Product brief](docs/PRODUCT.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Development roadmap](docs/ROADMAP.md)
- [Testing & verification log](docs/TESTING.md)
