# Start at boot

Easiest: **Settings > Automation > Start at Pi boot** in the launcher
(uses the file `pi/install.sh` copies to /opt/pi-console).

By hand:

```sh
sudo install -m 644 pi/later-systemd/pi-launcher.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now pi-launcher
```

For the heartbeat shutdown, also uncomment `shutdown_after_heartbeat_loss_secs`
in `/opt/pi-console/config.toml` and allow passwordless poweroff:

```sh
echo "$USER ALL=(root) NOPASSWD: /usr/bin/systemctl poweroff" | sudo tee /etc/sudoers.d/pi-console
sudo chmod 440 /etc/sudoers.d/pi-console
```
