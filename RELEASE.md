# Koeji 0.1.0-beta.1 release

Use a writable user directory. Packages contain the daemon, dashboard, CLI and setup helpers. No model weights, recordings, history or credentials are bundled. The local commands below require Python 3, uv and internet access for the initial model installation. The default for local Clean is OpenWhispr with automatic spoken-list formatting. Audio filters are off.

## Windows x64

Extract the entire ZIP to a new folder. Open PowerShell in it. The executables are unsigned. Verify the ZIP against the supplied SHA-256 digest before use.

```powershell
py scripts/setup-local.py parakeet rewrite
.\koeji-daemon.exe --local parakeet --clean
```

Focus Notepad and use Ctrl+Alt+K to start and stop speaking. Open the dashboard via the tray or run `.\koeji-ui.exe`. Use `.\koeji.exe status` or `.\koeji.exe quit` in a second terminal. To use a different shortcut, restart with `--hotkey Ctrl+Shift+K`.

## Arch Linux x86_64

```sh
sudo pacman -U ./koeji-0.1.0-2-x86_64.pkg.tar.zst
export KOEJI_LOCAL_DIR="$HOME/.local/share/koeji/local"
python3 /usr/share/doc/koeji/scripts/setup-local.py parakeet rewrite --root "$KOEJI_LOCAL_DIR"
koeji-daemon --local parakeet --clean
```

Run as your usual user in the graphical session. Install clipboard tools and bind `koeji toggle` using the [Linux guide](docs/LINUX.md). For a systemd user service, use `systemctl --user edit koeji-daemon` and set these lines before starting it.

```ini
[Service]
Environment=KOEJI_LOCAL_DIR=%h/.local/share/koeji/local
ExecStart=
ExecStart=/usr/bin/koeji-daemon --local parakeet --clean
```

To check a Windows extraction after model setup, quit any running daemon and run `py scripts/local-smoke.py --bin-dir . --speak` from the extracted folder. This test plays a sentence, uses the default microphone and temporary clipboard, and opens an isolated editor and history database. Keep the editor focused.

## First use and recovery

- For cloud transcription without local models, run `koeji-daemon --set-key Groq` and then `koeji-daemon` without local flags on a new profile. On Windows prefix commands with `.\`. Check the selected providers before recording. Local flags override saved model choices until restart.
- Missing models or failed rewrite: repeat the setup command for the same folder. Check the microphone with `koeji-daemon --list-mics`. If cleanup fails use Copy or Retry to recover the unedited text. Use Raw by omitting `--clean` from the local command.
- Failed paste: focus an editable field, then choose Retry. Use Copy last only if you intend to replace the clipboard. If the daemon is already running, quit it before restarting or updating. Do not start both the service and the manual daemon.
- History is unencrypted. To erase retained transcripts open Settings, scroll to Local history, click Clear all history and confirm. Reopen History to verify the list and activity are empty. This leaves settings, snippets, credentials, model files and the system clipboard intact.
- Before upgrading, stop the daemon and dashboard. Back up the Koeji data directory if needed. Extract into a new folder and keep the previous version until the new build passes a test dictation. To roll back, stop the new version and restore the previous binaries and matching data backup. Windows uses `%LOCALAPPDATA%\Koeji`. Linux uses `$XDG_DATA_HOME/koeji` or `~/.local/share/koeji`.
