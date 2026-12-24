# Koeji v0.1.0-beta.2

This prerelease includes a portable Windows x64 ZIP. Linux users can build from the tagged source. See the [Linux guide](docs/LINUX.md) for prerequisites.

Use a writable user directory. Packages contain one application executable and setup helpers. No model weights, recordings, history or credentials are bundled. In current source builds, open Settings → Transcription, select Local and a model, optionally configure Rewrite, then click Set up & save. Setup needs internet access the first time. Use Retry after a failed download. The optional manual commands below also work with beta 2 and require Python 3 and uv. The default for local Clean is OpenWhispr with automatic spoken-list formatting. Recordings without detected speech are skipped.

## Windows x64

Extract the entire ZIP to a new folder. Open PowerShell in it. The executable is unsigned. Verify the ZIP against the supplied SHA-256 digest before use.

```powershell
py scripts/setup-local.py parakeet rewrite
.\koeji.exe --local parakeet --clean
```

Focus Notepad and use Ctrl+Alt+K to start and stop speaking. Open the dashboard via the tray or run `.\koeji.exe`. Use `.\koeji.exe status` or `.\koeji.exe quit` in a second terminal. Record a different shortcut in Settings ? Recording.

## Arch Linux x86_64 (build from source)

From the repository root, build the package first with `cd packaging/arch && KOEJI_SRC=$(git rev-parse --show-toplevel) makepkg -si`.

```sh
export KOEJI_LOCAL_DIR="$HOME/.local/share/koeji/local"
python3 /usr/share/doc/koeji/scripts/setup-local.py parakeet rewrite --root "$KOEJI_LOCAL_DIR"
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
