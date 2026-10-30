# Pi Retro Console

A console for a Raspberry Pi on a CRT TV, styled like a classic console menu:
rounded tiles, a curved bottom panel with the clock, live tile previews.
Apps: Games (RetroArch), Spotify now-playing fed by your Mac, Clock, Settings.
Native Rust + SDL2 on KMS/DRM, no X11, no browser.

Design notes: `../Pi Retro Console.docx`.

## Structure

```
pi-retro-console/
├── Cargo.toml                 Rust workspace
├── config.toml                dev config (Mac, windowed)
├── crates/
│   ├── launcher/              the home screen (binary: pi-launcher)
│   │   └── src/
│   │       ├── main.rs        SDL loop, display hand-off to child apps
│   │       ├── app.rs         state machine: screens, idle ladder, auto-open, power (unit tested)
│   │       ├── screens.rs     drawing for home / now playing / clock / ambient
│   │       ├── render.rs      rounded font + shapes, theme, overscan-safe layout
│   │       ├── settings.rs    Settings app (rows, values, saving)
│   │       ├── i18n.rs        French / English strings and dates
│   │       ├── wiimote.rs     Wii Remote over Bluetooth (Linux evdev)
│   │       ├── sys.rs         start at boot, reboot, Pi address
│   │       ├── art.rs         album art decoding
│   │       ├── input.rs       keyboard + controllers -> 6 actions
│   │       ├── ipc.rs         LAN listener (JSON lines, token)
│   │       ├── manifest.rs    plug-in app loader
│   │       ├── runner.rs      runs external apps (RetroArch)
│   │       └── config.rs
│   └── protocol/              message format shared by all now-playing sources
├── apps/                      one folder per tile, each with manifest.toml
│   ├── retroarch/             "Games" (+ hotkey overrides: Select+Start quits)
│   ├── spotify/               built-in now-playing screen
│   ├── clock/                 built-in clock
│   └── settings/              built-in settings
├── assets/fonts/              M PLUS Rounded 1c (SIL OFL, embedded in the binary)
├── bridge/mac/                Spotify -> Pi bridge (AppleScript, Spotify Free OK), started by hand
│   └── later/                 launchd auto-start (not used for now)
├── pi/                        Pi OS Lite setup: boot snippets, install.sh, run.sh
│   └── later-systemd/         start at boot + heartbeat shutdown (not used for now)
├── buildroot/                 final read-only image (later)
├── roms/                      your own dumps (git-ignored)
└── scripts/                   run-mac.sh, demo-music.sh
```

## Run it on the Mac

One-time setup (SDL2 is already installed through Homebrew):

```sh
brew install rustup
echo 'export PATH="$(brew --prefix rustup)/bin:$PATH"' >> ~/.zshrc
source ~/.zshrc
rustup default stable
```

Then:

```sh
./scripts/run-mac.sh          # 640x480 window
./scripts/demo-music.sh       # in another terminal: fake track, screen switches to now playing
# with a cover: python3 bridge/mac/spotify_bridge.py --host 127.0.0.1 --token dev-token --demo --demo-art file:///path/to/image.jpg
```

Controls: arrows, Enter/Space = select, Esc/Backspace = back, Cmd+Q = quit.
Any USB/Bluetooth game controller works too (D-pad or stick, A = select, B = back).
Wii Remote (Pi only): D-pad, 2/A = select, 1/B/Home = back.

## Games

The **Jeux** tile opens the console picker (only consoles that have games, with a
count), then the game list (names cleaned of tags like "(USA)"). Selecting a game
starts RetroArch with the right core; Select+Start (Wii Remote: - and +) returns
to the list. The last tile opens RetroArch's own menu (cores, controller setup).

Games live only on the Pi in `/data/roms/<console>/`. Add them through the
network share: Finder > Go > Connect to Server > `smb://pi-console.local` > **Jeux**.

| Folder | Console | Core | Files |
|---|---|---|---|
| atari2600 | Atari 2600 | stella2014 | .a26 .bin |
| nes | NES | fceumm | .nes .fds |
| snes | Super Nintendo | snes9x | .sfc .smc |
| gb / gbc | Game Boy / Color | gambatte | .gb / .gbc |
| gba | Game Boy Advance | mgba | .gba |
| mastersystem | Master System | genesis_plus_gx | .sms |
| genesis | Mega Drive | genesis_plus_gx | .md .gen .smd .bin |
| n64 | Nintendo 64 | mupen64plus_next | .n64 .z64 .v64 |
| psx | PlayStation | pcsx_rearmed | .chd .cue .pbp .m3u |
| dreamcast | Dreamcast | flycast | .chd .gdi .cdi .m3u |

Cartridge systems also accept .zip. Cores are installed by `pi/install-cores.sh`
(official libretro builds; re-run to update). A missing core shows a message
instead of starting RetroArch.

## Settings

The Settings tile changes these live and saves them to `settings.toml` next to
`config.toml` (which is never rewritten). Delete `settings.toml` to reset.

- Automation: open Spotify on play, close after pause, power off when the Mac sleeps, start at Pi boot
- Screen: floating clock delay, black screen delay, overscan margin
- Controllers: Wii Remote held sideways/upright, connection status
- Language (Français/English), 12/24 h clock
- Mac bridge status, Pi address and token (read-only)
- Reboot, power off, quit (press twice to confirm)

For real Spotify data instead of the demo:

```sh
python3 bridge/mac/spotify_bridge.py --host 127.0.0.1 --token dev-token
```

macOS asks once to let Terminal/python3 control Spotify: allow it.

## Add an app

Create `apps/<name>/manifest.toml`:

```toml
name    = "Photos"
name_fr = "Photos"
icon    = "P"              # built-in: gamepad, music, clock, wrench, gear, or any letter
# icon_image = "icon.png"  # or your own PNG/JPEG in this folder (fits 88x88, transparency OK)
color   = "#8E44AD"
order   = 40

[launch]
kind    = "command"          # or kind = "builtin" + screen = "now_playing" | "clock"
program = "/usr/bin/fbi"
args    = ["-a", "{app_dir}/pictures"]
```

No launcher code changes needed. While a `command` app runs, the launcher
releases the display and takes it back when the app exits.

## Message protocol

TCP port 7878, one JSON object per line, sent only when something changes:

```json
{"token":"…","type":"now_playing","title":"…","artist":"…","album":"…",
 "duration_ms":200000,"position_ms":12000,"state":"playing","is_ad":false,"source":"mac"}
{"token":"…","type":"heartbeat"}
```

`art_b64` (optional) is the cover as base64 JPEG/PNG, sent once per track: the Mac downloads it so the Pi needs no internet.
`position_ms` is optional (Last.fm has none; the launcher estimates and shows `~`).
Any source that speaks this works: the Mac bridge, a future Last.fm poller, an Android companion.

## Deploy to the Pi (Pi OS Lite)

Manual mode for now: you start everything by hand, nothing starts at boot or login,
and the Pi never powers itself off.

```sh
# on the Pi, once (Pi OS Lite 64-bit)
git clone <this repo> && cd pi-retro-console
./pi/setup.sh          # Rust, build, RetroArch, cores, Jeux share, permissions
```

Edit `/boot/firmware/config.txt` as `pi/boot/config.txt.snippet` says (replace the
`vc4-kms-v3d` line, append the rest) and add
`pi/boot/cmdline.txt.snippet` to the single line in `/boot/firmware/cmdline.txt`, then reboot.
Set the same token in `/opt/pi-console/config.toml` and in the bridge command below.

Every session:

```sh
# on the Pi (SSH)
./pi/run.sh

# on the Mac
python3 bridge/mac/spotify_bridge.py --host pi-console.local --token <token>
```

### Wii Remote (Bluetooth)

`install.sh` already sets `ClassicBondedOnly=false` in `/etc/bluetooth/input.conf`
(recent BlueZ rejects Wii Remotes otherwise). Then, once:

```sh
sudo bluetoothctl
power on
agent on
default-agent
scan on
# press the red SYNC button under the battery cover, then quickly:
pair <MAC>
trust <MAC>
connect <MAC>
scan off
exit
```

Afterwards any button reconnects it. Check: `grep -A1 "Wii Remote" /proc/bus/input/devices`.
Alone it plays 2-button systems (Atari, NES, Game Boy, Master System) held sideways;
a Classic Controller Pro plugged into it covers everything else.

Cable: the Pi jack is TRRS. Use a Pi-compatible AV cable, generic camcorder cables
often swap video and ground.

## Build plan

- [x] 1. Launcher + now-playing screen (prototype)
- [ ] 2. RetroArch on the Pi, test Select+Start exit
- [ ] 3. Mac bridge on the real Pi (manual start)
- [ ] 4. Buildroot image (see `buildroot/README.md`)

## TODO

- ROM browser tile per system (launch RetroArch with a core + ROM directly)
- Last.fm source (`bridge/lastfm/`) for listening on the phone
- Photo slideshow for the ambient screen
- Automation still manual: bridge at login (`bridge/mac/later/`), smart plug power-on from the Mac
- Event-driven Swift bridge (Spotify distributed notifications) instead of polling AppleScript

## Tests

```sh
cargo test     # state machine, protocol, manifests, text layout
```
