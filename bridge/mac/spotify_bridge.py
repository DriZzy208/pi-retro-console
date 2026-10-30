#!/usr/bin/env python3
"""Mac -> Pi now-playing bridge (works with Spotify Free, no API key).

Reads the Spotify desktop app through AppleScript every second and pushes
a JSON line to the Pi launcher only when something changes. Also sends a
heartbeat every 30 s so the Pi knows the Mac is awake (power management).

Usage:
    python3 spotify_bridge.py --host pi-console.local --token SECRET
    python3 spotify_bridge.py --host 127.0.0.1 --token dev-token --demo

Standard library only, so the system python3 works under launchd.
"""

from __future__ import annotations

import argparse
import base64
import json
import socket
import subprocess
import sys
import time
import urllib.request

POLL_SECS = 1.0
HEARTBEAT_SECS = 30.0
# Resend if the real position drifts this far from what the Pi predicts
# (seek, scrub), even if the track didn't change.
SEEK_TOLERANCE_MS = 3000

# Covers bigger than this are skipped (Spotify's are about 30 to 150 KB).
MAX_ART_BYTES = 1_000_000

APPLESCRIPT = r'''
if application "Spotify" is running then
    tell application "Spotify"
        set t to current track
        set out to (player state as string) & tab & (name of t) & tab & (artist of t) & tab & (album of t)
        set out to out & tab & (duration of t) & tab & (player position as string)
        set out to out & tab & (artwork url of t) & tab & (spotify url of t)
        return out
    end tell
else
    return "notrunning"
end if
'''


def read_spotify() -> dict | None:
    try:
        raw = subprocess.run(
            ["osascript", "-e", APPLESCRIPT],
            capture_output=True, text=True, timeout=5,
        ).stdout.strip()
    except (subprocess.TimeoutExpired, FileNotFoundError):
        return None
    if not raw or raw == "notrunning":
        return None
    parts = raw.split("\t")
    if len(parts) < 8:
        return None
    state, title, artist, album, duration, position, art_url, uri = parts[:8]
    # French locale macOS prints "12,345" for player position.
    try:
        position_ms = int(float(position.replace(",", ".")) * 1000)
    except ValueError:
        position_ms = 0
    try:
        duration_ms = int(duration)
    except ValueError:
        duration_ms = 0
    return {
        "type": "now_playing",
        "title": title,
        "artist": artist,
        "album": album,
        "duration_ms": duration_ms,
        "position_ms": position_ms,
        "state": state if state in ("playing", "paused", "stopped") else "stopped",
        "art_url": art_url or None,
        "is_ad": uri.startswith("spotify:ad:"),
        "source": "mac",
    }


_art_cache: dict[str, str | None] = {}


def fetch_art_b64(url: str | None) -> str | None:
    """Download a cover once and return it base64-encoded (cached per URL)."""
    if not url:
        return None
    if url in _art_cache:
        return _art_cache[url]
    data = None
    try:
        with urllib.request.urlopen(url, timeout=5) as resp:
            raw = resp.read(MAX_ART_BYTES + 1)
        if len(raw) <= MAX_ART_BYTES:
            data = base64.b64encode(raw).decode("ascii")
    except OSError as e:
        print(f"[bridge] cover download failed: {e}", flush=True)
    if len(_art_cache) > 50:
        _art_cache.clear()
    _art_cache[url] = data
    return data


def demo_track(started: float) -> dict:
    elapsed = int((time.time() - started) * 1000)
    duration = 45_000
    return {
        "type": "now_playing",
        "title": "Démo: Le Retour",
        "artist": "Pi Retro Console",
        "album": "Test Album",
        "duration_ms": duration,
        "position_ms": elapsed % duration,
        "state": "playing",
        "art_url": args_demo_art,
        "is_ad": False,
        "source": "mac",
    }


args_demo_art: str | None = None


class Link:
    """Persistent TCP connection to the Pi, reconnecting on failure."""

    def __init__(self, host: str, port: int, token: str):
        self.addr = (host, port)
        self.token = token
        self.sock: socket.socket | None = None

    def send(self, payload: dict) -> bool:
        line = json.dumps({"token": self.token, **payload}, ensure_ascii=False) + "\n"
        for _ in range(2):
            try:
                if self.sock is None:
                    self.sock = socket.create_connection(self.addr, timeout=3)
                self.sock.sendall(line.encode("utf-8"))
                return True
            except OSError:
                self.close()
        return False

    def close(self) -> None:
        if self.sock is not None:
            try:
                self.sock.close()
            except OSError:
                pass
        self.sock = None


def changed(prev: dict | None, cur: dict | None, prev_at: float) -> bool:
    if cur is None:
        return False
    if prev is None:
        return True
    for key in ("title", "artist", "album", "state", "is_ad"):
        if prev.get(key) != cur.get(key):
            return True
    if cur["state"] == "playing":
        expected = prev["position_ms"] + int((time.time() - prev_at) * 1000)
        return abs(cur["position_ms"] - expected) > SEEK_TOLERANCE_MS
    return False


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--host", required=True, help="Pi address, e.g. pi-console.local")
    ap.add_argument("--port", type=int, default=7878)
    ap.add_argument("--token", required=True)
    ap.add_argument("--demo", action="store_true", help="send a fake track (no Spotify needed)")
    ap.add_argument("--demo-art", help="cover URL (http/https/file://) for --demo")
    args = ap.parse_args()
    global args_demo_art
    args_demo_art = args.demo_art

    link = Link(args.host, args.port, args.token)
    last_sent: dict | None = None
    last_sent_at = 0.0
    last_art_url: str | None = None
    last_beat = 0.0
    started = time.time()
    was_connected = None

    while True:
        now = time.time()
        cur = demo_track(started) if args.demo else read_spotify()

        if changed(last_sent, cur, last_sent_at):
            msg = dict(cur)
            # Send the cover only when it changed, or on a fresh connection
            # (the launcher may have restarted and lost it).
            if cur.get("art_url") and (cur["art_url"] != last_art_url or link.sock is None):
                art = fetch_art_b64(cur["art_url"])
                if art:
                    msg["art_b64"] = art
            ok = link.send(msg)
            if ok:
                last_sent, last_sent_at = cur, now
                if "art_b64" in msg:
                    last_art_url = cur["art_url"]
                print(f"[bridge] {cur['state']}: {cur['title']} - {cur['artist']}", flush=True)
            if ok != was_connected:
                print(f"[bridge] {'connected to' if ok else 'cannot reach'} {args.host}:{args.port}", flush=True)
                was_connected = ok

        if now - last_beat >= HEARTBEAT_SECS:
            if link.send({"type": "heartbeat"}):
                last_beat = now

        time.sleep(POLL_SECS)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        sys.exit(0)
