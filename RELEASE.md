# Koeji v0.1.0-beta.2

This prerelease includes prebuilt binaries for **Windows x64** (`.zip`), **Arch Linux x86_64** (`.pkg.tar.zst`), and **generic Linux x86_64** (`.tar.gz`, built on Ubuntu 24.04 for glibc 2.39+ distributions). See the [Linux guide](docs/LINUX.md) for desktop prerequisites.

Use a writable user directory. Packages contain one application executable and setup helpers. No model weights, recordings, history or credentials are bundled. Open **Settings → Transcription**, select **Local** and a model, optionally configure **Rewrite**, then click **Set up & save**. Koeji installs Python, dependencies, and models automatically with progress and **Retry** on errors (internet required for first-time setup). Closing the dashboard unloads the WebView to keep tray memory around ~5 MiB while dictation and hotkeys remain active. The optional manual commands below also work and require Python 3 and `uv`. The default for local Clean is OpenWhispr with automatic spoken-list formatting. Recordings without detected speech are skipped.

## Windows x64

Extract the entire ZIP to a new folder. Open PowerShell in it. The executable is unsigned. Verify the ZIP against the supplied SHA-256 digest before use.

```powershell
py scripts/setup-local.py parakeet rewrite
.\koeji.exe --local parakeet --clean
```

Focus Notepad and use Ctrl+Alt+K to start and stop speaking. Open the dashboard via the tray or run `.\koeji.exe`. Use `.\koeji.exe status` or `.\koeji.exe quit` in a second terminal. Record a different shortcut in Settings → Recording.

## Arch Linux x86_64

Download `koeji-0.1.0-4-x86_64.pkg.tar.zst` and install with `sudo pacman -U ./koeji-0.1.0-4-x86_64.pkg.tar.zst` (or build from source with `cd packaging/arch && KOEJI_SRC=$(git rev-parse --show-toplevel) makepkg -si`).

## Other Linux x86_64 distributions

Download and extract `koeji-0.1.0-beta.2-linux-x86_64.tar.gz` (built on Ubuntu 24.04; requires glibc 2.39+, `webkit2gtk-4.1`, `libayatana-appindicator3`, ALSA, and Vulkan).

```sh
tar -xzf koeji-0.1.0-beta.2-linux-x86_64.tar.gz
cd koeji-0.1.0-beta.2-linux-x86_64
./koeji
```

Or install the binary onto your `PATH` (for example `install -Dm755 koeji ~/.local/bin/koeji`). For optional manual local model setup from the terminal:

```sh
export KOEJI_LOCAL_DIR="$HOME/.local/share/koeji/local"
python3 scripts/setup-local.py parakeet rewrite --root "$KOEJI_LOCAL_DIR"
koeji --local parakeet --clean
```

Run as your usual user in the graphical session. Install clipboard tools and bind `koeji toggle` using the [Linux guide](docs/LINUX.md). For a systemd user service, use `systemctl --user edit koeji-daemon` and set these lines before starting it.

```ini
[Service]
Environment=KOEJI_LOCAL_DIR=%h/.local/share/koeji/local
ExecStart=
ExecStart=/usr/bin/koeji --daemon --local parakeet --clean
```

To check a Windows extraction after model setup, quit any running daemon and run `py scripts/local-smoke.py --bin-dir . --speak` from the extracted folder. This test plays a sentence, uses the default microphone and temporary clipboard, and opens an isolated editor and history database. Keep the editor focused.

## First use and recovery

- For cloud transcription without local models, run `koeji --set-key Groq` and then `koeji` without local flags on a new profile. On Windows prefix commands with `.\`. Check the selected providers before recording. Local flags override saved model choices until restart.
- For missing models or a failed rewrite, save your local selection again in Settings or repeat the manual setup for the same folder. Check the microphone with `koeji --list-mics`. If cleanup fails use Copy or Retry to recover the unedited text. Use Raw by omitting `--clean` from the local command.
- Failed paste: focus an editable field, then choose Retry. Use Copy last only if you intend to replace the clipboard. If the daemon is already running, quit it before restarting or updating. Do not start both the service and the manual daemon.
- History is unencrypted. To erase retained transcripts open History, click Clear history and confirm. Reopen History to verify the list and activity are empty. This leaves settings, snippets, credentials, model files and the system clipboard intact.
- Before upgrading, stop the daemon and dashboard. Back up the Koeji data directory if needed. Extract into a new folder and keep the previous version until the new build passes a test dictation. To roll back, stop the new version and restore the previous binaries and matching data backup. Windows uses `%LOCALAPPDATA%\Koeji`. Linux uses `$XDG_DATA_HOME/koeji` or `~/.local/share/koeji`.
