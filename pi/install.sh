#!/usr/bin/env bash
# Run ON THE PI (Pi OS Lite), from the repo root, after `cargo build --release`.
# Copies the launcher to /opt/pi-console. Nothing starts at boot by default:
# start it with ./pi/run.sh, or turn on "Start at Pi boot" in Settings.
set -euo pipefail

DEST=/opt/pi-console
BIN=target/release/pi-launcher

[[ -x "$BIN" ]] || { echo "Build first: cargo build --release"; exit 1; }

sudo apt-get install -y retroarch libsdl2-2.0-0

sudo mkdir -p "$DEST" /data/{roms,saves,states,bios}
sudo mkdir -p /data/roms/{atari2600,nes,snes,gb,gbc,gba,mastersystem,genesis,n64,psx,dreamcast}
sudo chown -R "$USER":"$USER" /data
sudo install -m 755 "$BIN" "$DEST/pi-launcher"
sudo rm -rf "$DEST/apps" && sudo cp -r apps "$DEST/apps"
[[ -f "$DEST/config.toml" ]] || sudo install -m 644 pi/config.pi.toml "$DEST/config.toml"
# The Settings app writes settings.toml here, so the folder must be ours.
sudo chown -R "$USER":"$USER" "$DEST"

# Needed to open the display, input devices (Wiimote) and audio without root.
sudo usermod -aG video,input,render,audio "$USER"

# Service file for the "Start at Pi boot" setting (not enabled here).
# The service runs as you (Bookworm has no default "pi" user).
sed -e "s/^User=.*/User=$USER/" -e "s/^Group=.*/Group=$USER/" \
    pi/later-systemd/pi-launcher.service > "$DEST/pi-launcher.service"

# Let the Settings app run exactly these commands without a password.
sudo tee /etc/sudoers.d/pi-console >/dev/null <<SUDO
$USER ALL=(root) NOPASSWD: /usr/bin/systemctl poweroff, /usr/bin/systemctl reboot, /usr/bin/systemctl enable $DEST/pi-launcher.service, /usr/bin/systemctl disable pi-launcher
SUDO
sudo chmod 440 /etc/sudoers.d/pi-console

# Network share "Jeux" -> /data/roms, so games can be dragged in from the
# Finder (Go > Connect to Server > smb://pi-console.local). Games live only on the Pi.
sudo apt-get install -y samba
if ! grep -q "^\[Jeux\]" /etc/samba/smb.conf; then
    sudo tee -a /etc/samba/smb.conf >/dev/null <<SMB

[Jeux]
   path = /data/roms
   browseable = yes
   writeable = yes
   valid users = $USER
   veto files = /._*/.DS_Store/
   delete veto files = yes
SMB
fi
echo "Choose a password for the Jeux network share (user $USER):"
sudo smbpasswd -a "$USER"
sudo systemctl restart smbd

# Emulator cores (official libretro builds).
./pi/install-cores.sh

# Recent BlueZ rejects Wii Remotes unless this is off.
if [[ -f /etc/bluetooth/input.conf ]]; then
    sudo sed -i 's/^#\?ClassicBondedOnly=.*/ClassicBondedOnly=false/' /etc/bluetooth/input.conf
    sudo systemctl restart bluetooth || true
fi

echo "Installed to $DEST. Set ipc.token in $DEST/config.toml."
echo "Log out and back in once (new groups), then start it with: ./pi/run.sh"
echo "Boot config: see pi/boot/*.snippet"
