#!/usr/bin/env bash
# One command on a fresh Pi OS Lite (64-bit), from the repo root:
#   ./pi/setup.sh
# Installs build tools and Rust, builds the launcher, then runs install.sh
# (RetroArch, cores, Jeux share, permissions). Safe to re-run to update.
set -euo pipefail
cd "$(dirname "$0")/.."

sudo apt-get update
sudo apt-get install -y git build-essential pkg-config libsdl2-dev curl unzip

if ! command -v cargo >/dev/null; then
    curl https://sh.rustup.rs -sSf | sh -s -- -y --profile minimal
fi
# shellcheck disable=SC1091
source "$HOME/.cargo/env"

# 2 parallel jobs: slower, but a 2 GB Pi 4 won't run out of memory.
echo "Building (about 10 to 20 minutes the first time)..."
CARGO_BUILD_JOBS=2 cargo build --release

./pi/install.sh
