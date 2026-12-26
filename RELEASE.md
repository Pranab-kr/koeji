# Native build and recovery

This branch builds Windows x64 ZIPs and Linux x86_64 tarballs. Use the existing beta 2 release notes only with that older build. Keep all three executables together with the bundled DLLs on Windows. The dashboard and CLI use `koeji`. Local transcription uses `koeji-speech` and local rewriting uses `koeji-rewrite`. The archives exclude weights and personal data.

## Build

Use the prerequisites in [README](README.md) and [Linux setup](docs/LINUX.md). Run these commands at the workspace root, choosing the package target for the host.

```sh
cargo build --workspace --release --locked
cargo run -p xtask --release --locked -- package linux
```

Use `package windows` for the Windows ZIP. The archives are written to `dist/`. The packager checks binary headers, starts both native workers on the target OS and reopens each archive. Generate and publish a checksum with each release. Windows binaries are unsigned unless signed separately.

For Arch, run `makepkg -si` inside `packaging/arch`. The package installs all three executables in `/usr/bin`. The optional systemd user unit starts only the daemon. Leave it disabled during normal desktop use.

## First use

Extract into a new directory. On Windows start `koeji.exe`. On Linux launch `./koeji` in a graphical session. Choose a transcription provider in Settings. For an offline profile choose Local, select a model, then select Raw or a local rewriter and save. Check progress in Settings. A manual example for Linux follows.

```sh
./koeji --setup parakeet openwhispr
./koeji --local parakeet --clean
```

Use `.\koeji.exe` in PowerShell. The first download requires access to Hugging Face. An absolute `KOEJI_LOCAL_DIR` selects the model directory. Keep that variable consistent between setup and use. Avoid sharing writable model directories with other users.

## Recovery

- Quit the previous version before replacing binaries. Back up the application data directory and keep matching previous binaries for rollback. Windows uses `%LOCALAPPDATA%\Koeji`. Linux uses `$XDG_DATA_HOME/koeji` or `~/.local/share/koeji`. Portable `local/` model directories are also supported. Existing Python environments are ignored and left untouched.
- Retry a failed download in Settings. Saving rechecks weights. Confirm both workers are installed beside the app and that the microphone appears in `koeji --list-mics`. A rewrite failure leaves the transcription available for recovery.
- If paste fails, focus an editable field and choose Retry. Copy last replaces the clipboard. Check the desktop helpers listed in Settings on Linux.
- History is stored unencrypted. Clear history requires confirmation. Clearing leaves settings, rules, credentials, model files and the system clipboard intact.
- Reopen the dashboard from the tray or launch Koeji again. Use `koeji quit` to stop the daemon.
