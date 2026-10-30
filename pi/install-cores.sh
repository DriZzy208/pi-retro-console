#!/usr/bin/env bash
# Run ON THE PI. Downloads the emulator cores the launcher uses, from the
# official libretro builds, into ~/.config/retroarch/cores.
# Re-run any time to update them.
set -euo pipefail

CORES=(stella2014 fceumm snes9x gambatte mgba genesis_plus_gx mupen64plus_next pcsx_rearmed flycast)

case "$(uname -m)" in
    aarch64) ARCH="linux/aarch64" ;;
    armv7l)  ARCH="linux/armv7-neon-hf" ;;
    x86_64)  ARCH="linux/x86_64" ;;
    *) echo "Unsupported architecture: $(uname -m)"; exit 1 ;;
esac
URL="https://buildbot.libretro.com/nightly/$ARCH/latest"
DEST="$HOME/.config/retroarch/cores"
mkdir -p "$DEST"
command -v unzip >/dev/null || sudo apt-get install -y unzip

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
for core in "${CORES[@]}"; do
    f="${core}_libretro.so"
    if curl -fsSL "$URL/$f.zip" -o "$TMP/$f.zip"; then
        unzip -o -q "$TMP/$f.zip" -d "$DEST"
        echo "ok    $core"
    else
        echo "FAIL  $core (not available for $ARCH)"
    fi
done
echo "Cores in $DEST"
