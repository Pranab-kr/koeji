#!/usr/bin/env bash
# Install only the package and its runtime dependencies before checking the loader.
set -euo pipefail
export LC_ALL=C
sed -i '/^[[:space:]]*NoExtract[[:space:]]*=/d' /etc/pacman.conf
pacman -Syu --noconfirm --needed diffutils
pacman -U --noconfirm /artifacts/"$PACKAGE"-[0-9]*.pkg.tar.zst
pacman -Qkk "$PACKAGE"
useradd -m tester

for bin in koeji koeji-speech koeji-rewrite; do
    if [[ $PACKAGE == koeji-bin ]]; then
        cmp "/artifacts/portable/$bin" "/usr/bin/$bin"
    fi
    # The dynamic loader can report a failed relocation on stderr and exit zero.
    if ! runuser -u tester -- ldd -r "/usr/bin/$bin" >"/tmp/$bin.libs" 2>&1 ||
        grep -E 'not found|undefined symbol|symbol lookup error' "/tmp/$bin.libs"; then
        cat "/tmp/$bin.libs" >&2
        exit 1
    fi
done

# Match xtask's startup probe without model weights or an audio device.
for worker in koeji-speech koeji-rewrite; do
    if runuser -u tester -- "/usr/bin/$worker" </dev/null 2>"/tmp/$worker.err" ||
        ! grep -Fq 'missing model' "/tmp/$worker.err"; then
        cat "/tmp/$worker.err" >&2
        exit 1
    fi
done

pacman -S --noconfirm --needed xorg-server-xvfb xorg-xauth openbox xdotool xclip xorg-xprop vulkan-swrast ttf-dejavu
install -m755 /artifacts/smoke /home/tester/smoke
su - tester -c 'koeji --help && CI=true KOEJI_BIN_DIR=/usr/bin xvfb-run -a ./smoke --simulate'
