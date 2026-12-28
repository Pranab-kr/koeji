# Koeji v0.1.0

## Install and verify

Use the [official release](https://github.com/Pranab-kr/koeji/releases/tag/v0.1.0) for the Windows x64 installer, Windows portable ZIP, Linux x86_64 archive and native Arch package. Model weights download separately from Settings.

1. Download the package and `SHA256SUMS` from the same release. In PowerShell, run `Get-FileHash .\koeji-0.1.0-windows-x86_64-setup.exe -Algorithm SHA256` and compare it with the matching line. On Linux, run `sha256sum --ignore-missing -c SHA256SUMS` from the download folder.
2. Quit any running copy from the tray, including a portable copy or standalone daemon. Back up the data directory before upgrading.
3. On Windows, run the installer for your account or extract the **entire** portable ZIP to a new directory. The application and installer are unsigned. Install the [Microsoft Visual C++ x64 runtime](https://aka.ms/vs/17/release/vc_redist.x64.exe) if required.
4. On Linux, extract with `tar --zstd -xf koeji-0.1.0-linux-x86_64.tar.zst` or install the native Arch package with `sudo pacman -U ./koeji-0.1.0-9-x86_64.pkg.tar.zst`. See the [Linux setup guide](https://github.com/Pranab-kr/koeji/blob/v0.1.0/docs/LINUX.md) for desktop dependencies.

Open Koeji from the Start menu or launch the extracted executable. On first launch, choose **Local** or **Cloud**, configure transcription, then choose **Raw** or a post-processing model. Finish setup while online if you need to download models. Existing users can change these choices in **Settings → Transcription** and **Settings → Rewrite**. Focus an editor and use **Ctrl+Alt+K** on Windows or X11. On Wayland configure your compositor shortcut in **Settings → Recording**.

## Upgrading from the betas

- Keep the matching workers with the app. Windows includes separate CPU and Vulkan workers so machines without a Vulkan driver can still use local inference. Avoid mixing old DLLs or workers with this build.
- Existing profiles default to automatic acceleration and a five-minute model timeout. To release memory immediately, use `koeji unload` while idle or quit from the tray.
- Parakeet now installs its CPU runtime on demand. Save the Parakeet selection once with internet access or run `koeji --setup parakeet`. The installer checks existing files and downloads only missing or damaged components. Setup needs Hugging Face for weights and GitHub for the Parakeet runtime.
- The default data folder is `%LOCALAPPDATA%\Koeji` on Windows and `$XDG_DATA_HOME/koeji` (usually `~/.local/share/koeji`) on Linux. A portable ZIP still uses per-user data by default. If weights are in an old portable `local/` folder, copy that folder to the new portable location or set `KOEJI_LOCAL_DIR` to an absolute private directory.

## Troubleshooting and removal

- For a failed model setup, check free space and network access, then retry in Settings. Use **CPU only** if GPU drivers cause problems. Check `koeji --list-mics` for microphone issues.
- If paste fails, refocus the intended editor and choose **Retry** or **Copy**. A failed rewrite leaves the original transcription available.
- Remove downloaded models in **Settings → Models**. Clear history separately. History is unencrypted. Clearing it preserves credentials, settings, rules and downloads.
- To uninstall on Windows, use **Settings → Apps → Installed apps**. The Windows uninstaller stops a running copy and removes both the application folder and `%LOCALAPPDATA%\Koeji` (settings, history and downloaded models). Upgrading keeps `%LOCALAPPDATA%\Koeji` intact. For a portable build, remove the extracted folder and `%LOCALAPPDATA%\Koeji`.

## Build and package

Install stable Rust, CMake, Clang and libclang. Linux build dependencies are in the [Linux guide](https://github.com/Pranab-kr/koeji/blob/v0.1.0/docs/LINUX.md). Windows needs Visual Studio C++ Build Tools, the Windows SDK, the Vulkan SDK, Ninja and Inno Setup 6.3 or newer.

Run these commands from the workspace root on Linux.

```sh
cargo build --workspace --release --locked --bins --example smoke
target/release/xtask package linux
```

On Windows run `.\packaging\windows\build.ps1` in PowerShell. It builds the portable ZIP and packages its contents into the installer. The script defaults to Ninja. For direct Cargo builds, set `$env:CMAKE_GENERATOR = 'Ninja'` first. If switching from MSBuild, clear the old native builds once with `cargo clean -p whisper-rs-sys -p llama-cpp-sys-2`. Output goes to `dist/`. The [verification guide](https://github.com/Pranab-kr/koeji/blob/v0.1.0/docs/TESTING.md) describes the PR, tag and Arch checks.

For a release, match the Git tag to the workspace version and increase the Arch package revision when reusing a package version. Verify the merged commit and its checks. Publish the tested installer, portable ZIP, Linux archive and native Arch package with their SHA-256 checksums. The alternative `koeji-bin` package verifies portable compatibility on Arch and is excluded from the release.
