<div align="center">

# Pi Retro Console

**A console menu for a Raspberry Pi on an old CRT TV.**

Rounded tiles, a clock under a curved panel, retro games through RetroArch and the song playing on my Mac,
drawn natively in Rust and SDL2. No desktop, no browser.

![Rust](https://img.shields.io/badge/Rust-SDL2-000000?logo=rust&logoColor=white)
![Raspberry Pi](https://img.shields.io/badge/Raspberry%20Pi-OS%20Lite%2064--bit-A22846?logo=raspberrypi&logoColor=white)
![KMS/DRM](https://img.shields.io/badge/display-KMS%2FDRM%2C%20no%20X11-555)
![Tests](https://img.shields.io/badge/tests-cargo%20test-2f7d32)

<img src="docs/screenshots/home.png" alt="Home screen: Games, Spotify, Clock and Settings tiles above a curved clock panel" width="560" />

<sub>Running in the 640×480 development window on a Mac. A photo on the real CRT is coming.</sub>

</div>

<details>
<summary><b>Table of contents</b></summary>

- [Why](#why)
- [Screenshots](#screenshots)
- [Features](#features)
- [Getting started](#getting-started)
- [Games](#games)
- [Settings](#settings)
- [Add an app](#add-an-app)
- [Now-playing protocol](#now-playing-protocol)
- [Deploy to the Pi](#deploy-to-the-pi)
- [Project structure](#project-structure)
- [Roadmap](#roadmap)
- [Credits](#credits)

</details>

## Why

I had a CRT TV and a Raspberry Pi doing nothing. Emulation front-ends exist, but they look like settings
menus and they take over the whole Pi. I wanted something that feels like turning on a console: one
screen, big tiles, the time, the music that is already playing in the room, and games one button away.

## Screenshots

| Now playing | Clock |
| :---: | :---: |
| <img src="docs/screenshots/now-playing.png" width="400" alt="Now playing: cover, title, artist and progress bar" /> | <img src="docs/screenshots/clock.png" width="400" alt="Clock screen with a spirograph drawing" /> |
| **Settings** | **Plug-in apps** |
| <img src="docs/screenshots/settings.png" width="400" alt="Settings list with language, clock and automation options" /> | Each tile is a folder with a `manifest.toml`.<br>See [Add an app](#add-an-app). |

## Features

- **Console-style home screen.** Rounded tiles, live previews, a curved bottom panel with the clock and date, sized for a 4:3 CRT with an overscan-safe layout.
- **Games.** A console picker that only shows systems you have games for, a cleaned-up game list, and RetroArch started with the right core. Select+Start brings you back.
- **Now playing.** The song, artist and cover from Spotify on the Mac, pushed over the LAN. Works with Spotify Free, no API key.
- **Idle states.** A floating clock, then a black screen, then the menu comes back on any button.
- **Controllers.** Keyboard, any USB or Bluetooth gamepad, or a Wii Remote held sideways or upright.
- **Plug-in apps.** Each tile is a folder with a `manifest.toml`. A new app needs no launcher code.
- **French and English**, 12 or 24 hour clock, all changed live from the Settings tile.
- **Unit tested** state machine, protocol, manifests and text layout.

## Getting started

Runs in a 640×480 window on a Mac for development. You need Homebrew, Rust and SDL2.

```sh
brew install rustup sdl2
rustup default stable

git clone https://github.com/DriZzy208/pi-retro-console.git
cd pi-retro-console
./scripts/run-mac.sh          # the launcher in a window
./scripts/demo-music.sh       # in a second terminal: a fake track, the screen switches to now playing
```

| Input | Select | Back |
|---|---|---|
| Keyboard | Enter or Space | Esc or Backspace |
| Gamepad | A | B |
| Wii Remote (Pi only) | 2 or A | 1, B or Home |

Arrows, D-pad or stick move between tiles. Cmd+Q quits on the Mac.

To see your real Spotify track instead of the demo:

```sh
python3 bridge/mac/spotify_bridge.py --host 127.0.0.1 --token dev-token
```

macOS asks once to let Terminal control Spotify.

## Games

The **Games** tile opens the console picker, then the game list. Games live on the Pi in
`/data/roms/<console>/` and are added through a network share: in Finder, Go > Connect to Server >
`smb://pi-console.local`. No ROMs are included in this repository.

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

Cartridge systems also accept `.zip`. `pi/install-cores.sh` installs the official libretro builds. A
missing core shows a message instead of starting RetroArch.

## Settings

The Settings tile changes these live and saves them to `settings.toml` (delete it to reset):

- Automation: open now playing when music starts, close it after a pause, power off when the Mac sleeps, start at boot
- Screen: floating clock and black screen delays, overscan margin
- Controllers: Wii Remote orientation and connection status
- Language and clock format
- Mac bridge status, Pi address and token
- Reboot, power off, quit (press twice to confirm)

## Add an app

Create `apps/<name>/manifest.toml`:

```toml
name    = "Photos"
name_fr = "Photos"
icon    = "P"                 # built-in: gamepad, music, clock, wrench, gear, or any letter
# icon_image = "icon.png"     # or your own PNG/JPEG, fits 88×88
color   = "#8E44AD"
order   = 40

[launch]
kind    = "command"           # or kind = "builtin" with screen = "now_playing" | "clock"
program = "/usr/bin/fbi"
args    = ["-a", "{app_dir}/pictures"]
```

While a `command` app runs, the launcher releases the display and takes it back when the app exits.

## Now-playing protocol

TCP port 7878, one JSON object per line, sent only when something changes:

```json
{"token":"…","type":"now_playing","title":"…","artist":"…","album":"…",
 "duration_ms":200000,"position_ms":12000,"state":"playing","is_ad":false,"source":"mac"}
{"token":"…","type":"heartbeat"}
```

`art_b64` (optional) carries the cover once per track, so the Pi never needs internet.
`position_ms` is optional; without it the launcher estimates progress and shows `~`.
Anything that speaks this format can be a source: the Mac bridge today, a Last.fm poller or a phone tomorrow.

## Deploy to the Pi

Target: Raspberry Pi OS Lite 64-bit, composite video to a CRT.

```sh
git clone https://github.com/DriZzy208/pi-retro-console.git && cd pi-retro-console
./pi/setup.sh          # Rust, build, RetroArch, cores, games share, permissions
```

Then edit `/boot/firmware/config.txt` and `cmdline.txt` as the snippets in `pi/boot/` describe, set
your own token in `/opt/pi-console/config.toml`, and reboot. Each session:

```sh
./pi/run.sh                                                              # on the Pi
python3 bridge/mac/spotify_bridge.py --host pi-console.local --token <token>   # on the Mac
```

<details>
<summary><b>Pairing a Wii Remote</b></summary>

`install.sh` already sets `ClassicBondedOnly=false` in `/etc/bluetooth/input.conf`, which recent BlueZ
needs for Wii Remotes. Then, once:

```sh
sudo bluetoothctl
power on
agent on
default-agent
scan on
# press the red SYNC button under the battery cover, then:
pair <MAC>
trust <MAC>
connect <MAC>
scan off
exit
```

Any button reconnects it afterwards. Alone it plays 2-button systems held sideways; a Classic Controller
Pro plugged into it covers the rest.

</details>

The Pi's AV jack is TRRS: use a Pi-compatible AV cable, generic camcorder cables often swap video and ground.

## Project structure

```
crates/
  launcher/        the home screen (binary: pi-launcher)
    main.rs        SDL loop, hands the display to child apps
    app.rs         state machine: screens, idle ladder, power (unit tested)
    screens.rs     home, now playing, clock, ambient
    render.rs      rounded font, shapes, theme, overscan-safe layout
    settings.rs    the Settings app
    wiimote.rs     Wii Remote over Bluetooth (evdev)
    ipc.rs         LAN listener (JSON lines + token)
    manifest.rs    plug-in app loader
    runner.rs      runs external apps such as RetroArch
  protocol/        message format shared by every now-playing source
apps/              one folder per tile, each with its manifest
bridge/mac/        Spotify to Pi bridge (AppleScript)
pi/                Pi OS Lite setup, boot snippets, run scripts
buildroot/         future read-only image
scripts/           run-mac.sh, demo-music.sh
```

## Roadmap

- [x] Launcher and now-playing screen
- [ ] RetroArch on the real Pi, Select+Start exit tested end to end
- [ ] Mac bridge against the real Pi
- [ ] Read-only Buildroot image that boots straight into the launcher
- [ ] Last.fm source, for music played on the phone
- [ ] Photo slideshow for the idle screen

## Tests

```sh
cargo test
```

## Credits

- Font: [M PLUS Rounded 1c](https://fonts.google.com/specimen/M+PLUS+Rounded+1c), SIL Open Font License, embedded in the binary.
- Emulation: [RetroArch](https://www.retroarch.com/) and the libretro cores listed above.
- Spotify is a trademark of Spotify AB; this project only reads what the desktop app is playing.

Made by [Noril Werlen](https://drizzy208.me) in Montréal.
