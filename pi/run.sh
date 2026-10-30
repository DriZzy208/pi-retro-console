#!/usr/bin/env bash
# Start the launcher by hand on the Pi (from SSH or the Pi's own console).
# Ctrl+C (in SSH) or Ctrl+Q (keyboard on the Pi) stops it.
set -euo pipefail
export SDL_VIDEODRIVER=kmsdrm
export SDL_AUDIODRIVER=alsa
cd /opt/pi-console
exec ./pi-launcher --config /opt/pi-console/config.toml "$@"
