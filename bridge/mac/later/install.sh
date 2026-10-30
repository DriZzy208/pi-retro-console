#!/usr/bin/env bash
# NOT USED FOR NOW (manual mode). Kept for later.
# Installs the bridge as a launchd agent so it starts at login.
# Usage: ./install.sh <pi-host> <token>      e.g. ./install.sh pi-console.local s3cret
#        ./install.sh --uninstall
set -euo pipefail

LABEL="com.nwmd.pi-console-bridge"
PLIST="$HOME/Library/LaunchAgents/$LABEL.plist"
HERE="$(cd "$(dirname "$0")" && pwd)"
BRIDGE="$(cd "$HERE/.." && pwd)/spotify_bridge.py"

if [[ "${1:-}" == "--uninstall" ]]; then
    launchctl bootout "gui/$(id -u)/$LABEL" 2>/dev/null || true
    rm -f "$PLIST"
    echo "Removed $LABEL"
    exit 0
fi

HOST="${1:?usage: install.sh <pi-host> <token>}"
TOKEN="${2:?usage: install.sh <pi-host> <token>}"

mkdir -p "$HOME/Library/LaunchAgents"
sed -e "s|__SCRIPT__|$BRIDGE|" \
    -e "s|__HOST__|$HOST|" \
    -e "s|__TOKEN__|$TOKEN|" \
    "$HERE/$LABEL.plist.template" > "$PLIST"

launchctl bootout "gui/$(id -u)/$LABEL" 2>/dev/null || true
launchctl bootstrap "gui/$(id -u)" "$PLIST"
echo "Installed $LABEL -> $HOST (log: /tmp/pi-console-bridge.log)"
echo "First run: macOS will ask to let python3 control Spotify. Allow it."
