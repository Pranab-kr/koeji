# Linux desktop setup

Run `koeji` in your graphical session. Keep both native inference workers next to the main executable. It contains the GPUI dashboard, daemon, CLI and native recording overlay. The tray needs a StatusNotifier host. Launch the app again to reopen a hidden dashboard if the desktop lacks one. Use `koeji quit` to stop it. The daemon uses ALSA and a private socket at `$XDG_RUNTIME_DIR/koeji.sock`. The included systemd unit is optional for headless use. Leave it disabled for ordinary desktop use.

## Portable download

Use the [Linux archive](https://github.com/Pranab-kr/koeji/releases/download/v0.1.0/koeji-0.1.0-linux-x86_64.tar.zst) on a compatible x86_64 system. The portable build runs on Ubuntu 24.04 CI. Install Zstandard, the Vulkan loader and a driver for your GPU. Extract with `tar --zstd -xf koeji-0.1.0-linux-x86_64.tar.zst`, open the extracted folder and run `./koeji`. Keep both workers alongside it. For compositor bindings, use the full executable path or add that folder to PATH.

## Arch Linux (`pacman`)

Install the prebuilt package directly with `pacman`:

```sh
sudo pacman -U ./koeji-0.1.0-6-x86_64.pkg.tar.zst
```

Or build natively from source using the included [PKGBUILD](https://github.com/Pranab-kr/koeji/blob/v0.1.0/packaging/arch/PKGBUILD):

```sh
cd packaging/arch
makepkg -si
```

Install the optional paste/clipboard helpers for your session:

- **Hyprland (Wayland):** `sudo pacman -S wl-clipboard` (optional fallback: `wtype`)
- **KDE Plasma (X11):** `sudo pacman -S xdotool xclip xorg-xprop`

Open Koeji and configure your provider in Settings. The default X11 shortcut is Ctrl+Alt+K. On Wayland, configure the shortcut manually in your compositor. Go to **Settings → Recording** and select Hyprland Lua, Hyprland legacy, Niri, Sway or another Wayland desktop. Copy a binding or the `koeji toggle` command. The app never modifies your compositor configuration.

Koeji checks the desktop’s clipboard and input programs on startup. If it reports missing tools, install the indicated packages and click **Refresh**. You can also use **Check again** in Recording. The check looks for executables on Koeji’s PATH. If your setup requires a separate service such as ydotoold, make sure that service is running.

## Other Wayland compositors

For Niri, add `Ctrl+Alt+K { spawn "koeji" "toggle"; }` inside the `binds` block in `~/.config/niri/config.kdl`. For Sway, add `bindsym Ctrl+Mod1+k exec koeji toggle` to `~/.config/sway/config`. Reload the configuration. Ensure `koeji` is on your compositor’s PATH. For paste shortcuts outside Hyprland, install wtype, dotool, or ydotool with ydotoold.

## Build and launch

Use a current stable Rust toolchain, pkg-config, a C compiler, ALSA, Fontconfig, FreeType, XKB Common, X11/XCB and Wayland development packages, and a working Vulkan driver. For Debian or Ubuntu, a starting set is

```sh
sudo apt install build-essential pkg-config cmake clang libclang-dev libasound2-dev libfontconfig-dev libfreetype-dev libxkbcommon-x11-dev libwayland-dev libxcb1-dev libx11-xcb-dev libvulkan-dev glslc spirv-headers
cargo build --locked --workspace
export PATH="$PWD/target/debug:$PATH"
koeji --simulate
```

On Arch, the build also requires `vulkan-headers`, `shaderc` and `spirv-headers`. Default builds require the Vulkan loader at runtime even with CPU inference. To build the workers without Vulkan, run `cargo build --release --locked -p koeji-speech -p koeji-rewrite --no-default-features`.

Run `koeji` from another terminal to view history. In simulator mode use `koeji start`, `koeji stop` and `koeji copy-last`. Use a desktop binding to test Retry with the editor still focused. The simulator never automatically inserts its sample. Run `koeji quit` before switching modes.

For real recordings run `koeji --set-key` and then `koeji` or `koeji --clean`. For local OpenWhispr, open Settings → Rewrite, choose Clean and Local, then click Set up & save. The dashboard downloads and verifies the model automatically. Raw needs no local model when using Groq. Linux uses the kernel keyring, which does not survive reboot. The daemon also accepts an existing `GROQ_API_KEY` environment variable. Audio is sent to the selected transcription provider when recording ends. See [provider settings](../README.md#cloud-providers-and-rewrite-modes) for additional credentials and rewrite modes. Use `--list-mics` and `--mic "exact device name"` if the default ALSA device is unsuitable.

SQLite history and settings live in `$XDG_DATA_HOME/koeji`, defaulting to `~/.local/share/koeji`. Simulator and live data are separate. History is unencrypted.

## Hyprland on Wayland

Install `wl-clipboard` (`wl-copy` and `wl-paste`). Optional input fallbacks are `wtype`, `dotool`, or `ydotool`. The daemon needs `hyprctl`, `WAYLAND_DISPLAY` and `HYPRLAND_INSTANCE_SIGNATURE` in its environment. Put the binaries on the compositor's `PATH` or substitute absolute paths. Use the binding syntax for your configuration. See the [Hyprland bindings guide](https://wiki.hypr.land/configuring/core/binds/).

```lua
hl.bind("SUPER + ALT + K", hl.dsp.exec_cmd("koeji toggle"))
hl.bind("SUPER + ALT + C", hl.dsp.exec_cmd("koeji copy-last"))
hl.bind("SUPER + ALT + V", hl.dsp.exec_cmd("koeji retry"))
```

For older hyprlang configurations

```ini
bind = SUPER ALT, K, exec, koeji toggle
bind = SUPER ALT, C, exec, koeji copy-last
bind = SUPER ALT, V, exec, koeji retry
```

The recording indicator uses a bottom overlay layer-shell surface with keyboard interactivity disabled. Active window detection queries `hyprctl -j activewindow` (checking `address`, `class`, `initialClass` and Hyprland `terminal` tags). Paste shortcuts first try Hyprland's native `send_shortcut` / `sendshortcut` dispatcher (which works cleanly on both native Wayland and XWayland/Chromium windows without `wtype`'s keycode-1 Escape bug), then fall back to `wtype`, `dotool`, and `ydotool` (auto-detecting `ydotoold` socket paths and 0.x/1.x syntax).

## Plasma on X11

Install `xdotool` and `xclip` (or `xsel`), plus `xprop` (`x11-utils` on Debian) for accurate `WM_CLASS` lookup. In KDE System Settings add command shortcuts using absolute paths, for example `/home/alex/.local/bin/koeji toggle` for `Meta+Alt+K`. Assign `copy-last` and `retry` similarly. Use a Plasma X11 session with `DISPLAY` set and `WAYLAND_DISPLAY` unset. These X11 instructions do not apply to KDE Wayland.

The pill is a non-activating X11 popup. The daemon checks the active X11 window ID and reads `WM_CLASS` (falling back to `xdotool getwindowclassname`) to choose the paste shortcut. After `xdotool key --clearmodifiers`, Koeji explicitly releases modifier keys to prevent latched XTEST modifiers when shortcut keys are released mid-paste, and falls back to `dotool` or `ydotool` if `xdotool` fails.

## Delivery and recovery

Both paths check the active window again before pasting. For automatic delivery outside known terminals, Koeji checks AT-SPI for a focused editable control. If the app does not expose one, use Copy or focus the intended editor and choose Retry. Retry explicitly sends the paste shortcut without the AT-SPI check. “Paste sent” means a shortcut was dispatched. Only the target app can confirm insertion. Known terminal emulators (including Konsole, Kitty, Alacritty, Ghostty, Foot, WezTerm, GNOME Terminal/Console/Ptyxis, Tilix, Yakuake, xterm/urxvt, Warp, Tabby and Hyprland `terminal`-tagged windows) receive `Ctrl+Shift+V`; other targets receive `Ctrl+V`. Check the result before using Retry. Do not dictate commands into a live shell during testing.

When the user belongs to the `input` group, Koeji passively reads `/dev/input/event*` via `EVIOCGKEY` to wait briefly until held hotkey modifiers are released before sending the paste chord; otherwise it degrades silently without needing extra permissions.

Koeji snapshots the preferred prior clipboard representation (preferring UTF-8 plain text when offered alongside HTML/metadata, or preserving binary formats such as PNG images up to 32 MiB) with a bounded process-group timeout so frozen selection owners never stall the daemon. After 600 ms, Koeji verifies the clipboard still holds its transcript before restoring the original content (or clearing an originally empty clipboard), while keeping any newer copy made in the meantime. Rapid back-to-back pastes preserve the original user clipboard rather than an intermediate transcript. Explicit Copy replaces clipboard contents. Use Copy last when injection fails or the target changed. Bind `koeji cancel` for keyboard cancellation. The tray menu also supports dictation, cancel, copy and quit.
