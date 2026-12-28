#!/usr/bin/env bash
# Run inside the Arch builder with the selected source checkout mounted at /src.
set -euo pipefail

deps=(base-devel zstd git alsa-lib fontconfig freetype2 libxkbcommon libxkbcommon-x11
      libxcb libx11 wayland vulkan-icd-loader)
if [[ $PACKAGE == koeji ]]; then
    deps+=(rustup pkgconf cmake clang vulkan-headers shaderc spirv-headers)
fi
pacman -Syu --noconfirm --needed "${deps[@]}"
useradd -m -u "$(stat -c %u /src)" builder

cd /src/packaging/arch
if [[ $PACKAGE == koeji-bin ]]; then
    # Strip the staging copies once. Keep the original Linux archive intact.
    portable=/artifacts/portable
    runuser -u builder -- tar --zstd -xf "$portable"/koeji-*-linux-x86_64.tar.zst \
        -C "$portable" --strip-components=1
    runuser -u builder -- strip --strip-unneeded "$portable"/{koeji,koeji-speech,koeji-rewrite}
    runuser -u builder -- env KOEJI_PORTABLE_DIR="$portable" makepkg -p PKGBUILD.bin --noconfirm
else
    runuser -u builder -- rustup default stable
    runuser -u builder -- env KOEJI_SRC=/src makepkg --check --noconfirm
    # Older tags may not build the example during workspace tests.
    editor=$PWD/src/target/release/examples/smoke
    if [[ ! -x $editor ]]; then
        cargo_home=()
        if [[ -d /src/packaging/arch/src/cargo ]]; then
            cargo_home=(CARGO_HOME=/src/packaging/arch/src/cargo)
        fi
        (cd /src && runuser -u builder -- env "${cargo_home[@]}" \
            CARGO_TARGET_DIR=/src/packaging/arch/src/target \
            cargo build --locked --release -p koeji --example smoke)
    fi
    install -m755 "$editor" /artifacts/smoke
fi
cp "$PACKAGE"-[0-9]*.pkg.tar.zst /artifacts/
