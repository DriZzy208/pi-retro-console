#!/usr/bin/env bash
# Sends a fake playing track to a local launcher (no Spotify needed).
set -euo pipefail
cd "$(dirname "$0")/.."
exec python3 bridge/mac/spotify_bridge.py --host 127.0.0.1 --token dev-token --demo
