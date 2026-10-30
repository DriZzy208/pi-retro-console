#!/usr/bin/env bash
# Run the launcher in a 640x480 window on the Mac.
# Needs: brew install rustup sdl2 && rustup default stable
set -euo pipefail
cd "$(dirname "$0")/.."
# Homebrew rustup is keg-only: put its cargo/rustc on PATH for this script.
export PATH="$(brew --prefix rustup)/bin:$HOME/.cargo/bin:$PATH"
export LIBRARY_PATH="$(brew --prefix)/lib${LIBRARY_PATH:+:$LIBRARY_PATH}"
exec cargo run -p launcher -- --config config.toml "$@"
