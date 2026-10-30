//! Drawing for every screen, in a white and glass style: a soft white backdrop
//! with blurred light spots, frosted-glass tiles and panels, glossy blue
//! selection. Pure presentation: reads `App`, never mutates it.
//!
//! Burn-in: the whole layout drifts a few pixels over minutes (pixel shift),
//! so no edge stays on the same phosphor for hours.

use crate::app::{App, Screen, GRID_COLS, GRID_ROWS};
use crate::art::ART_SIZE;
use crate::config::ClockStyle;
use crate::i18n::{self, t};
use crate::manifest::{AppEntry, BuiltinScreen, Launch};
use crate::render::{fit, mix, paint_backdrop, rgb, text_width, theme, wrap, Blob, Gfx, Layout, Weight};
use crate::settings::{Item, Kind, ITEMS};
use chrono::{Local, Timelike};
use protocol::PlayerState;
use sdl2::pixels::Color;
use sdl2::rect::Rect;
use std::time::Instant;

const R_TILE: i32 = 18;
const BAR_H: i32 = 46; // bottom hint bar height (inside the safe area)
/// Approximate colour of glass over the backdrop, for rounding image corners.
const GLASS_FILL: Color = Color::RGB(249, 251, 253);

/// Slow pixel shift: up to 6 px sideways, 4 px vertically, over ~25 min.
fn pixel_shift(app: &App, now: Instant) -> (i32, i32) {
    let t = now.duration_since(app.started).as_secs_f32();
    ((6.0 * (t / 240.0).sin()).round() as i32, (4.0 * (t / 310.0).sin()).round() as i32)
}

pub fn draw(g: &mut Gfx, app: &App, now: Instant) {
    let d = &app.cfg.display;
    let mut lay = Layout::new(d.width, d.height, d.safe_area_percent);
    let (dx, dy) = pixel_shift(app, now);
    lay.safe.offset(dx, dy);

    match app.screen {
        Screen::Home => home(g, app, &lay),
        Screen::NowPlaying => now_playing(g, app, &lay, now),
        Screen::Clock => clock(g, app, &lay, now),
        Screen::Settings => settings(g, app, &lay, now),
        Screen::Games => games_grid(g, app, &lay),
        Screen::GameList => game_list(g, app, &lay),
        Screen::Ambient => ambient(g, app, &lay, now),
        Screen::Black => g.clear(Color::BLACK),
    }

    if let Some((msg, _)) = &app.toast {
        let s = lay.safe;
        let msg = fit(msg, s.width() as i32 - 40, 20, Weight::Regular);
        let w = text_width(&msg, 20, Weight::Regular) + 40;
        let r = Rect::new(s.center().x() - w / 2, s.bottom() - BAR_H - 52, w as u32, 40);
        g.fill_round(r, 20, Color::RGBA(30, 40, 55, 215));
        g.text_center(&msg, r.center().x(), r.y() + 8, 20, Weight::Regular, theme::ON_ACCENT);
    }
    g.present();
}

// ---------------------------------------------------------------- common

/// Default backdrop: white to pale blue-grey, with three soft light spots.
fn backdrop(g: &mut Gfx, lay: &Layout) {
    let (w, h) = (lay.w as u32, lay.h as u32);
    g.backdrop(1, w, h, || {
        let fw = w as f32;
        let fh = h as f32;
        paint_backdrop(w, h, theme::BG_TOP, theme::BG_BOTTOM, &[
            Blob { x: fw * 0.12, y: fh * 0.12, radius: fw * 0.55, color: Color::RGB(178, 224, 248), strength: 0.55 },
            Blob { x: fw * 0.92, y: fh * 0.30, radius: fw * 0.45, color: Color::RGB(198, 238, 228), strength: 0.45 },
            Blob { x: fw * 0.62, y: fh * 0.95, radius: fw * 0.50, color: Color::RGB(218, 222, 250), strength: 0.50 },
        ])
    });
}

/// Backdrop tinted by the current cover (painted once per cover).
fn cover_backdrop(g: &mut Gfx, lay: &Layout, tint: Option<(u64, Color)>) {
    let Some((id, c)) = tint else { return backdrop(g, lay) };
    let (w, h) = (lay.w as u32, lay.h as u32);
    let soft = mix(c, Color::RGB(255, 255, 255), 0.35);
    g.backdrop(1000 + id, w, h, || {
        let fw = w as f32;
        let fh = h as f32;
        paint_backdrop(w, h, theme::BG_TOP, mix(theme::BG_BOTTOM, c, 0.15), &[
            Blob { x: fw * 0.22, y: fh * 0.30, radius: fw * 0.60, color: soft, strength: 0.55 },
            Blob { x: fw * 0.88, y: fh * 0.85, radius: fw * 0.50, color: soft, strength: 0.40 },
            Blob { x: fw * 0.85, y: fh * 0.05, radius: fw * 0.35, color: Color::RGB(190, 228, 248), strength: 0.35 },
        ])
    });
}

/// Glass shape: an ellipse bump on top of a full-width bar (the home panel).
fn glass_panel(g: &mut Gfx, lay: &Layout, panel_top: i32, bump_cx: i32, bump_cy: i32, rx: i32, ry: i32) {
    let top = (bump_cy - ry).min(panel_top);
    let span = |y: i32| -> Option<(i32, i32)> {
        if y >= panel_top {
            return Some((0, lay.w));
        }
        let d = (y - bump_cy) as f32 / ry as f32;
        if d.abs() > 1.0 {
            return None;
        }
        let half = (rx as f32 * (1.0 - d * d).sqrt()).round() as i32;
        Some((bump_cx - half, bump_cx + half))
    };
    // Soft shadow line, then the glass body with a vertical gradient.
    for y in top..lay.h {
        let Some((a, b)) = span(y) else { continue };
        let t = (y - top) as f32 / (lay.h - top).max(1) as f32;
        let alpha = (220.0 - 50.0 * t) as u8;
        g.fill(Rect::new(a, y, (b - a) as u32, 1), Color::RGBA(255, 255, 255, alpha));
    }
    // Bright rim along the top edge, with a faint darker line above it.
    // The bump's arc and the flat bar are handled separately so no line
    // ever crosses the clock.
    let white = Color::RGBA(255, 255, 255, 255);
    let ellipse = |y: i32| -> Option<(i32, i32)> {
        let d = (y - bump_cy) as f32 / ry as f32;
        (d.abs() <= 1.0).then(|| {
            let half = (rx as f32 * (1.0 - d * d).sqrt()).round() as i32;
            (bump_cx - half, bump_cx + half)
        })
    };
    for y in (bump_cy - ry)..panel_top {
        let Some((a, b)) = ellipse(y) else { continue };
        let (pa, pb) = ellipse(y - 1).unwrap_or((bump_cx, bump_cx));
        let left = Rect::new(a, y, (pa - a).max(1) as u32, 1);
        let right = Rect::new(pb.min(b - 1), y, (b - pb).max(1) as u32, 1);
        for seg in [left, right] {
            g.fill(seg, white);
            g.fill(Rect::new(seg.x(), y - 1, seg.width(), 1), theme::GLASS_EDGE);
        }
    }
    // Flat part: only outside the bump.
    let (ea, eb) = ellipse(panel_top).unwrap_or((bump_cx, bump_cx));
    for (x0, x1) in [(0, ea), (eb, lay.w)] {
        if x1 > x0 {
            g.fill(Rect::new(x0, panel_top, (x1 - x0) as u32, 1), white);
            g.fill(Rect::new(x0, panel_top - 1, (x1 - x0) as u32, 1), theme::GLASS_EDGE);
        }
    }
}

fn fill_ellipse(g: &mut Gfx, cx: i32, cy: i32, rx: i32, ry: i32, c: Color) {
    for dy in -ry..=ry {
        let f = 1.0 - (dy as f32 / ry as f32).powi(2);
        let half = (rx as f32 * f.max(0.0).sqrt()).round() as i32;
        g.fill(Rect::new(cx - half, cy + dy, (2 * half).max(1) as u32, 1), c);
    }
}

/// One button hint: a glossy key badge and a label on a glass pill.
fn hint(g: &mut Gfx, x: i32, y: i32, key: &str, label: &str) -> i32 {
    let w = 34 + 10 + text_width(label, 20, Weight::Regular) + 18;
    g.glass(Rect::new(x, y, w as u32, 34), 17);
    g.glossy(Rect::new(x + 4, y + 4, 26, 26), 13, theme::GLOSS_TOP, theme::GLOSS_BOTTOM);
    g.text_center(key, x + 17, y + 5, 18, Weight::Bold, theme::ON_ACCENT);
    g.text(label, x + 34 + 8, y + 5, 20, Weight::Regular, theme::TEXT);
    w
}

/// Bottom glass bar with button hints, used by every app screen.
fn hint_bar(g: &mut Gfx, lay: &Layout, hints: &[(&str, &str)]) {
    let s = lay.safe;
    let top = s.bottom() - BAR_H;
    let bar = Rect::new(-2, top, (lay.w + 4) as u32, (lay.h - top + 8) as u32);
    g.fill_round_grad(bar, 0, Color::RGBA(255, 255, 255, 170), Color::RGBA(255, 255, 255, 120));
    g.fill(Rect::new(0, top - 1, lay.w as u32, 1), theme::GLASS_EDGE);
    g.fill(Rect::new(0, top, lay.w as u32, 1), Color::RGB(255, 255, 255));
    let mut x = s.x();
    for (k, l) in hints {
        x += hint(g, x, top + 7, k, l) + 10;
    }
}

/// Screen title in the top-left of the safe area.
fn title(g: &mut Gfx, lay: &Layout, text: &str) {
    g.text(text, lay.safe.x(), lay.safe.y(), 28, Weight::Bold, theme::TEXT);
}

fn clock_text(app: &App) -> (String, &'static str) {
    i18n::time(app.cfg.ui.clock_24h, &Local::now())
}

/// Selection: blue halo, glass body, 3 px glossy-blue rim.
fn selected_glass(g: &mut Gfx, r: Rect, radius: i32) {
    let halo = Rect::new(r.x() - 6, r.y() - 6, r.width() + 12, r.height() + 12);
    g.fill_round(halo, radius + 6, Color::RGBA(45, 180, 232, 70));
    g.glass(r, radius);
    g.ring_round(r, radius, 3, theme::ACCENT);
}

// ---------------------------------------------------------------- icons

fn music_note(g: &mut Gfx, cx: i32, cy: i32, size: i32, c: Color) {
    let head = size / 5;
    g.fill_circle(cx - size / 6, cy + size / 4, head, c);
    g.fill(Rect::new(cx - size / 6 + head - 4, cy - size / 3, 5, (size / 4 + size / 3) as u32), c);
    g.fill_round(Rect::new(cx - size / 6 + head - 4, cy - size / 3, (size / 3) as u32, (size / 7).max(4) as u32), 3, c);
}

/// Small controller pictogram for the status button.
fn gamepad_glyph(g: &mut Gfx, cx: i32, cy: i32, c: Color) {
    g.fill_round(Rect::new(cx - 17, cy - 9, 34, 19), 9, c);
    g.fill(Rect::new(cx - 13, cy - 2, 9, 3), theme::ON_ACCENT);
    g.fill(Rect::new(cx - 10, cy - 5, 3, 9), theme::ON_ACCENT);
    g.fill_circle(cx + 6, cy + 1, 2, theme::ON_ACCENT);
    g.fill_circle(cx + 11, cy - 3, 2, theme::ON_ACCENT);
}

fn draw_icon(g: &mut Gfx, app: &App, e: &AppEntry, cx: i32, cy: i32, size: i32, bg: Color) {
    let color = rgb(e.rgb);
    let name = e.manifest.icon.as_deref().unwrap_or("");
    let is_spotify = matches!(e.manifest.launch, Launch::Builtin { screen: BuiltinScreen::NowPlaying });
    let is_clock = matches!(e.manifest.launch, Launch::Builtin { screen: BuiltinScreen::Clock });

    // A custom image always wins (e.g. the official Spotify icon).
    if let Some(icon) = &e.icon {
        g.image(icon, cx, cy);
        return;
    }
    // Otherwise, live previews: the cover on the music tile, real hands on the clock.
    if is_spotify || name == "music" {
        if let Some(art) = app.track.as_ref().and_then(|t| t.art.as_ref()) {
            let side = size + size / 3;
            let r = Rect::new(cx - side / 2, cy - side / 2, side as u32, side as u32);
            g.cover(art, r);
            g.mask_corners(r, 10, bg);
            return;
        }
        g.fill_circle(cx, cy, size / 2 + 4, color);
        music_note(g, cx + 4, cy, size, theme::ON_ACCENT);
        return;
    }
    if is_clock || name == "clock" {
        let rad = size / 2 + 4;
        g.ring(cx, cy, rad, 6, color, theme::TILE);
        let now = Local::now();
        let (h, m) = ((now.hour() % 12) as f32, now.minute() as f32);
        let ang = |frac: f32| frac * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let ah = ang((h + m / 60.0) / 12.0);
        let am = ang(m / 60.0);
        g.line(cx, cy, cx + (ah.cos() * rad as f32 * 0.5) as i32, cy + (ah.sin() * rad as f32 * 0.5) as i32, 6, theme::TEXT);
        g.line(cx, cy, cx + (am.cos() * rad as f32 * 0.75) as i32, cy + (am.sin() * rad as f32 * 0.75) as i32, 4, theme::TEXT);
        g.fill_circle(cx, cy, 5, color);
        return;
    }
    match name {
        "gamepad" => {
            let w = size + size / 2;
            let h = size - size / 6;
            let body = Rect::new(cx - w / 2, cy - h / 2, w as u32, h as u32);
            g.fill_round(body, h / 2, color);
            // D-pad
            let (dx, dy, arm) = (cx - w / 4, cy, size / 7);
            g.fill(Rect::new(dx - arm * 3 / 2, dy - arm / 2, (arm * 3) as u32, arm as u32), theme::ON_ACCENT);
            g.fill(Rect::new(dx - arm / 2, dy - arm * 3 / 2, arm as u32, (arm * 3) as u32), theme::ON_ACCENT);
            // Buttons
            g.fill_circle(cx + w / 4 - arm, cy + arm / 2, arm * 2 / 3 + 1, theme::ON_ACCENT);
            g.fill_circle(cx + w / 4 + arm, cy - arm / 2, arm * 2 / 3 + 1, theme::ON_ACCENT);
        }
        "wrench" => {
            // Diagonal wrench: open jaw top-left, rounded handle bottom-right.
            let f = size as f32;
            let th = (f / 5.5) as i32;
            let (hx, hy) = (cx - (f * 0.22) as i32, cy - (f * 0.22) as i32); // head centre
            let (ex, ey) = (cx + (f * 0.36) as i32, cy + (f * 0.36) as i32); // handle end
            g.line(hx, hy, ex, ey, th, color);
            g.fill_circle(ex, ey, th / 2 + 1, color);
            g.fill_circle(hx, hy, (f * 0.25) as i32, color);
            // Jaw: a slot cut from the head toward the top-left, plus its round bottom.
            let jaw = (f * 0.12) as i32;
            g.line(hx - jaw / 2, hy - jaw / 2, hx - (f * 0.16) as i32, hy - (f * 0.16) as i32, (f / 6.0) as i32, bg);
            g.fill_circle(hx - jaw / 3, hy - jaw / 3, (f / 12.0) as i32 + 1, bg);
            // Hole near the end of the handle.
            g.fill_circle(ex - th / 3, ey - th / 3, (th / 4).max(2), bg);
        }
        "gear" => {
            let rad = size / 2;
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let (x1, y1) = (cx + (a.cos() * rad as f32 * 1.05) as i32, cy + (a.sin() * rad as f32 * 1.05) as i32);
                g.line(cx, cy, x1, y1, size / 5, color);
            }
            g.fill_circle(cx, cy, rad * 4 / 5, color);
            g.fill_circle(cx, cy, rad / 3, bg);
        }
        _ => {
            g.fill_circle(cx, cy, size / 2 + 4, color);
            let s = e.icon_char().to_string();
            g.text_center(&s, cx, cy - size / 3, (size * 2 / 3) as u32, Weight::Bold, theme::ON_ACCENT);
        }
    }
}

// ---------------------------------------------------------------- home

fn home(g: &mut Gfx, app: &App, lay: &Layout) {
    backdrop(g, lay);
    let s = lay.safe;
    let lang = app.cfg.ui.language;

    // Glass panel with a raised centre for the clock.
    let panel_top = s.bottom() - 70;
    let bump_cy = panel_top + 4;
    glass_panel(g, lay, panel_top, lay.w / 2, bump_cy, 176, 40);

    // Grid of glass tiles, empty slots included.
    let gap = 14;
    let grid_top = s.y();
    let grid_bottom = bump_cy - 46;
    let tile_w = (s.width() as i32 - gap * (GRID_COLS as i32 - 1)) / GRID_COLS as i32;
    let tile_h = (grid_bottom - grid_top - gap * (GRID_ROWS as i32 - 1)) / GRID_ROWS as i32;
    let first = app.first_visible_row() * GRID_COLS;

    for slot in 0..GRID_COLS * GRID_ROWS {
        let col = (slot % GRID_COLS) as i32;
        let row = (slot / GRID_COLS) as i32;
        let r = Rect::new(s.x() + col * (tile_w + gap), grid_top + row * (tile_h + gap), tile_w as u32, tile_h as u32);
        let idx = first + slot;
        let Some(entry) = app.apps.get(idx) else {
            // Empty slot: faint frosted pane.
            g.fill_round_grad(r, R_TILE, Color::RGBA(255, 255, 255, 90), Color::RGBA(255, 255, 255, 50));
            g.stroke_round(r, R_TILE, Color::RGBA(150, 165, 180, 55));
            continue;
        };
        let selected = idx == app.selected;
        if selected {
            selected_glass(g, r, R_TILE);
        } else {
            g.glass(r, R_TILE);
        }
        let label_h = 30;
        draw_icon(g, app, entry, r.center().x(), r.y() + (tile_h - label_h) / 2 + 2, 56, GLASS_FILL);
        let name = fit(entry.display_name(lang), tile_w - 16, 22, Weight::Bold);
        let c = if selected { theme::ACCENT_DARK } else { theme::TEXT };
        g.text_center(&name, r.center().x(), r.bottom() - label_h - 4, 22, Weight::Bold, c);
    }

    // More apps than slots: small arrow under the grid.
    let total_rows = app.apps.len().div_ceil(GRID_COLS);
    if total_rows > app.first_visible_row() + GRID_ROWS {
        g.text_right("v", s.right(), grid_bottom + 2, 20, Weight::Bold, theme::TEXT_SOFT);
    }

    // Clock in the raised centre: thin digits, small date.
    let (time, suffix) = clock_text(app);
    let px = 54;
    let tw = text_width(&time, px, Weight::Light);
    let tx = lay.w / 2 - tw / 2;
    g.text(&time, tx, bump_cy - 38, px, Weight::Light, theme::TEXT);
    if !suffix.is_empty() {
        g.text(suffix, tx + tw + 6, bump_cy - 6, 16, Weight::Bold, theme::TEXT_SOFT);
    }
    let date = i18n::short_date(lang, &Local::now());
    g.text_center(&date, lay.w / 2, bump_cy + 22, 20, Weight::Regular, theme::TEXT_SOFT);

    // Round glass status buttons: controllers (left), Mac link (right).
    let by = s.bottom() - 32;
    let playing = app.track.as_ref().is_some_and(|t| t.info.state == PlayerState::Playing);
    g.glass(Rect::new(s.x(), by - 28, 56, 56), 28);
    let pads = app.controllers;
    gamepad_glyph(g, s.x() + 28, by, if pads > 0 { theme::ACCENT } else { theme::BORDER });
    if pads > 1 {
        g.glossy(Rect::new(s.x() + 36, by - 30, 22, 22), 11, theme::GLOSS_TOP, theme::GLOSS_BOTTOM);
        g.text_center(&pads.min(9).to_string(), s.x() + 47, by - 29, 15, Weight::Bold, theme::ON_ACCENT);
    }

    let mac_ok = app.last_heartbeat.is_some_and(|t| t.elapsed().as_secs() < 45);
    let rx = s.right() - 56;
    g.glass(Rect::new(rx, by - 28, 56, 56), 28);
    let c = if mac_ok { theme::OK } else { theme::BORDER };
    g.fill_round(Rect::new(rx + 14, by - 14, 28, 20), 3, c); // screen
    g.fill(Rect::new(rx + 24, by + 6, 8, 5), c); // stand
    g.fill(Rect::new(rx + 19, by + 11, 18, 3), c);

    // What's playing, under the date.
    if let Some(track) = app.track.as_ref().filter(|_| playing) {
        let line = format!("{} - {}", track.info.title, track.info.artist);
        let line = fit(&line, s.width() as i32 - 180, 18, Weight::Regular);
        g.text_center(&line, lay.w / 2, s.bottom() - 22, 18, Weight::Regular, theme::TEXT_SOFT);
    }
}

// ---------------------------------------------------------------- now playing

fn now_playing(g: &mut Gfx, app: &App, lay: &Layout, now: Instant) {
    let s = lay.safe;
    let lang = app.cfg.ui.language;
    let tint = app.track.as_ref().and_then(|t| t.art.as_ref()).map(|a| (a.id, rgb(a.avg)));
    cover_backdrop(g, lay, tint);
    hint_bar(g, lay, &[("B", t(lang, "back"))]);

    // Nothing playing (opened by hand): app icon on a glass card + hint.
    let Some(track) = app.track.as_ref().filter(|t| t.info.state != PlayerState::Stopped) else {
        let card = Rect::new(s.center().x() - 200, s.y() + 30, 400, 250);
        g.glass(card, 28);
        let spotify = app.apps.iter().find(|e| matches!(e.manifest.launch, Launch::Builtin { screen: BuiltinScreen::NowPlaying }));
        let icon_y = card.y() + 70;
        match spotify.and_then(|e| e.icon.as_ref()) {
            Some(icon) => g.image(icon, card.center().x(), icon_y),
            None => {
                g.fill_circle(card.center().x(), icon_y, 38, Color::RGB(29, 185, 84));
                music_note(g, card.center().x() + 4, icon_y, 56, theme::ON_ACCENT);
            }
        }
        g.text_center(t(lang, "nothing_playing"), card.center().x(), card.y() + 130, 30, Weight::Bold, theme::TEXT);
        for (i, line) in wrap(t(lang, "nothing_hint"), card.width() as i32 - 48, 20, Weight::Regular, 2).iter().enumerate() {
            g.text_center(line, card.center().x(), card.y() + 176 + i as i32 * 26, 20, Weight::Regular, theme::TEXT_SOFT);
        }
        return;
    };
    let info = &track.info;
    if info.is_ad {
        g.text_center(t(lang, "ad"), s.center().x(), s.center().y() - 40, 40, Weight::Bold, theme::TEXT_SOFT);
        return;
    }

    // Big cover in a glass frame.
    let side = ART_SIZE as i32;
    let frame = Rect::new(s.x(), s.y(), (side + 14) as u32, (side + 14) as u32);
    g.glass(frame, 18);
    let art = Rect::new(frame.x() + 7, frame.y() + 7, side as u32, side as u32);
    if let Some(cover) = &track.art {
        g.cover(cover, art);
    } else {
        let seed = info.album.bytes().chain(info.artist.bytes()).fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
        let c = Color::RGB((seed >> 16) as u8 | 0x50, (seed >> 8) as u8 | 0x50, seed as u8 | 0x50);
        g.fill(art, c);
        music_note(g, art.center().x() + 10, art.center().y(), 130, theme::ON_ACCENT);
    }
    g.mask_corners(art, 12, GLASS_FILL);

    if info.state != PlayerState::Playing {
        g.fill_round(art, 12, Color::RGBA(0, 0, 0, 110));
        let c = art.center();
        if info.state == PlayerState::Paused {
            g.fill_round(Rect::new(c.x() - 38, c.y() - 46, 26, 92), 9, Color::RGBA(255, 255, 255, 235));
            g.fill_round(Rect::new(c.x() + 12, c.y() - 46, 26, 92), 9, Color::RGBA(255, 255, 255, 235));
        } else {
            g.fill_round(Rect::new(c.x() - 40, c.y() - 40, 80, 80), 12, Color::RGBA(255, 255, 255, 235));
        }
    }

    // Text column.
    let tx = frame.right() + 22;
    let tw = s.right() - tx;
    let mut y = s.y() + 6;
    for line in wrap(&info.title, tw, 28, Weight::Bold, 3) {
        g.text(&line, tx, y, 28, Weight::Bold, theme::TEXT);
        y += 34;
    }
    y += 8;
    for line in wrap(&info.artist, tw, 22, Weight::Regular, 2) {
        g.text(&line, tx, y, 22, Weight::Regular, theme::TEXT_SOFT);
        y += 28;
    }
    if !info.album.is_empty() {
        y += 4;
        g.text(&fit(&info.album, tw, 20, Weight::Regular), tx, y, 20, Weight::Regular, theme::TEXT_SOFT);
    }

    // Progress: glass track, glossy fill.
    let bar = Rect::new(s.x(), frame.bottom() + 16, s.width(), 14);
    g.fill_round_grad(bar, 7, Color::RGBA(255, 255, 255, 150), Color::RGBA(255, 255, 255, 210));
    g.stroke_round(bar, 7, theme::GLASS_EDGE);
    let pos = track.position_ms(now);
    if info.duration_ms > 0 {
        let frac = (pos as f32 / info.duration_ms as f32).clamp(0.0, 1.0);
        let w = (bar.width() as f32 * frac) as u32;
        if w >= 14 {
            g.glossy(Rect::new(bar.x(), bar.y(), w, bar.height()), 7, theme::GLOSS_TOP, theme::GLOSS_BOTTOM);
        }
    }
    let ty = bar.bottom() + 6;
    let est = if info.position_ms.is_none() { "~" } else { "" };
    g.text(&format!("{est}{}", crate::render::fmt_ms(pos)), s.x(), ty, 20, Weight::Regular, theme::TEXT_SOFT);
    if info.duration_ms > 0 {
        g.text_right(&crate::render::fmt_ms(info.duration_ms), s.right(), ty, 20, Weight::Regular, theme::TEXT_SOFT);
    }
}

// ---------------------------------------------------------------- clock

fn clock(g: &mut Gfx, app: &App, lay: &Layout, now: Instant) {
    let style = app.cfg.ui.clock_style;
    let secs = now.duration_since(app.started).as_secs_f32();
    crate::clockface::background(g, lay, style, secs);
    let lang = app.cfg.ui.language;
    hint_bar(g, lay, &[("B", t(lang, "back"))]);
    let s = lay.safe;
    let cx = s.center().x();
    let wall = Local::now();
    let (time, suffix) = clock_text(app);

    if style == ClockStyle::Retro {
        // No card: big digits with sky/white/peach bands, like a chrome title.
        let px = 118;
        let tw = text_width(&time, px, Weight::Bold);
        let x = cx - tw / 2;
        let y = s.y() + 2;
        g.text(&time, x + 3, y + 4, px, Weight::Bold, Color::RGBA(30, 60, 120, 60)); // shadow
        g.text_bands(&time, x, y, px, Weight::Bold, &[
            Color::RGB(40, 140, 225),
            Color::RGB(90, 180, 240),
            Color::RGB(170, 220, 250),
            Color::RGB(255, 255, 255),
            Color::RGB(255, 205, 160),
            Color::RGB(245, 150, 120),
        ]);
        if !suffix.is_empty() {
            g.text(suffix, x + tw + 8, y + 78, 24, Weight::Bold, theme::ACCENT_DARK);
        }
        let date = i18n::long_date(lang, &wall);
        let dw = text_width(&date, 22, Weight::Regular) + 36;
        // Date sits on the floor, under the sun, so the sun stays visible.
        let pill = Rect::new(cx - dw / 2, s.bottom() - BAR_H - 52, dw as u32, 36);
        g.glass(pill, 18);
        g.text_center(&date, cx, pill.y() + 6, 22, Weight::Regular, theme::TEXT);
        return;
    }

    // Glass card with thin digits and a seconds bar that sweeps once a minute.
    let card = Rect::new(cx - 240, s.y() + 14, 480, 236);
    g.glass(card, 28);
    let px = 128;
    let tw = text_width(&time, px, Weight::Light);
    g.text(&time, cx - tw / 2, card.y() + 22, px, Weight::Light, theme::TEXT);
    if !suffix.is_empty() {
        g.text(suffix, cx + tw / 2 + 8, card.y() + 108, 24, Weight::Bold, theme::TEXT_SOFT);
    }

    let track = Rect::new(card.x() + 48, card.bottom() - 46, card.width() - 96, 10);
    g.fill_round_grad(track, 5, Color::RGBA(200, 212, 224, 140), Color::RGBA(225, 232, 240, 160));
    let frac = (wall.second() as f32 + wall.nanosecond().min(999_999_999) as f32 / 1e9) / 60.0;
    let w = (track.width() as f32 * frac) as u32;
    if w >= 10 {
        g.glossy(Rect::new(track.x(), track.y(), w, track.height()), 5, theme::GLOSS_TOP, theme::GLOSS_BOTTOM);
    }
    g.text_right(&format!("{:02}", wall.second()), track.right(), track.bottom() + 6, 16, Weight::Regular, theme::TEXT_SOFT);

    // Date on a glass pill under the card (readable over any animation).
    let date = i18n::long_date(lang, &wall);
    let dw = text_width(&date, 24, Weight::Regular) + 40;
    let pill = Rect::new(cx - dw / 2, card.bottom() + 16, dw as u32, 40);
    g.glass(pill, 20);
    g.text_center(&date, cx, pill.y() + 7, 24, Weight::Regular, theme::TEXT);
}

// ---------------------------------------------------------------- games

/// Card sizes are quantised so the glyph cache doesn't grow with every
/// animation frame.
fn qpx(px: f32) -> u32 {
    ((px / 2.0).round() as u32 * 2).max(10)
}

/// How items sit on the ring.
#[derive(Clone, Copy)]
enum RingMode {
    /// Evenly around the whole circle (few items: the consoles).
    Full,
    /// Fixed spacing (`slots` per turn), only the front arc shown (many items).
    Arc { slots: f32, max_angle: f32 },
}

/// Lays `n` items on a carousel ring seen from slightly above and draws them
/// back to front. `view` is the (eased, continuous) index facing the viewer.
fn ring(
    g: &mut Gfx,
    n: usize,
    view: f32,
    mode: RingMode,
    (cx, cy, rx, ry): (i32, i32, i32, i32),
    (cw, ch): (i32, i32),
    draw: &mut dyn FnMut(&mut Gfx, usize, Rect, f32, bool),
) {
    if n == 0 {
        return;
    }
    let (slots, max_angle) = match mode {
        RingMode::Full => (n.min(10) as f32, if n > 10 { std::f32::consts::PI * 0.85 } else { f32::MAX }),
        RingMode::Arc { slots, max_angle } => (slots, max_angle),
    };
    let spacing = std::f32::consts::TAU / slots;
    let mut items: Vec<(f32, usize, f32)> = Vec::new(); // (depth, index, angle)
    for i in 0..n {
        let mut d = i as f32 - view;
        d -= n as f32 * (d / n as f32).round();
        let ang = d * spacing;
        if ang.abs() > max_angle {
            continue;
        }
        items.push((ang.cos(), i, ang));
    }
    items.sort_by(|a, b| a.0.total_cmp(&b.0));

    // Soft floor shadow under the ring.
    fill_ellipse(g, cx, cy + ry + ch / 2 + 6, rx + 50, ry / 2 + 6, Color::RGBA(40, 60, 90, 16));

    for (z, i, ang) in items {
        let scale = 0.5 + 0.5 * (z + 1.0) / 2.0;
        let x = cx + (rx as f32 * ang.sin()) as i32;
        let y = cy + (ry as f32 * z) as i32;
        let (w, h) = ((cw as f32 * scale) as i32, (ch as f32 * scale) as i32);
        let r = Rect::new(x - w / 2, y - h / 2, w as u32, h as u32);
        let front = (i as f32 - view).abs() < 0.5 || (n as f32 - (i as f32 - view).abs()).abs() < 0.5;
        draw(g, i, r, scale, front);
    }
}

fn ring_card(g: &mut Gfx, r: Rect, scale: f32, front: bool) {
    let radius = (18.0 * scale) as i32;
    if front { selected_glass(g, r, radius) } else { g.glass(r, radius) }
}

/// Big caption under the ring (name + detail), like a channel title.
fn ring_caption(g: &mut Gfx, lay: &Layout, title_text: &str, sub: &str) {
    let s = lay.safe;
    let y = s.bottom() - BAR_H - 70;
    let title_text = fit(title_text, s.width() as i32, 28, Weight::Bold);
    g.text_center(&title_text, s.center().x(), y, 28, Weight::Bold, theme::TEXT);
    g.text_center(sub, s.center().x(), y + 36, 18, Weight::Regular, theme::TEXT_SOFT);
}

fn ring_geometry(lay: &Layout) -> (i32, i32, i32, i32) {
    let s = lay.safe;
    (s.center().x(), s.y() + 128, (s.width() as i32) * 2 / 5, 58)
}

fn games_grid(g: &mut Gfx, app: &App, lay: &Layout) {
    backdrop(g, lay);
    let lang = app.cfg.ui.language;
    hint_bar(g, lay, &[("B", t(lang, "back")), ("A", t(lang, "select")), ("<>", t(lang, "turn"))]);
    title(g, lay, t(lang, "games"));
    let s = lay.safe;

    if app.library.is_empty() {
        g.text_right(t(lang, "no_games"), s.right(), s.y() + 6, 20, Weight::Bold, theme::WARN);
    }

    let icon = app
        .apps
        .iter()
        .find(|e| matches!(e.manifest.launch, Launch::Builtin { screen: BuiltinScreen::Games }))
        .and_then(|e| e.icon.clone());

    ring(g, app.games_tiles(), app.sys_view, RingMode::Full, ring_geometry(lay), (176, 124), &mut |g, i, r, sc, front| {
        ring_card(g, r, sc, front);
        let cx = r.center().x();
        let fg = if front { theme::ACCENT_DARK } else { theme::TEXT };
        match app.library.get(i) {
            Some(sg) => {
                let c = rgb(sg.sys.rgb);
                let (bw, bh) = ((100.0 * sc) as i32, (52.0 * sc) as i32);
                let badge = Rect::new(cx - bw / 2, r.y() + (16.0 * sc) as i32, bw as u32, bh as u32);
                g.glossy(badge, (14.0 * sc) as i32, mix(c, Color::RGB(255, 255, 255), 0.25), c);
                let px = qpx(26.0 * sc);
                g.text_center(sg.sys.badge, cx, badge.y() + (bh - px as i32) / 2 - 1, px, Weight::Bold, theme::ON_ACCENT);
                let npx = qpx(18.0 * sc);
                let name = fit(sg.sys.name(lang), r.width() as i32 - 12, npx, Weight::Bold);
                g.text_center(&name, cx, r.bottom() - (34.0 * sc) as i32, npx, Weight::Bold, fg);
            }
            None => {
                match &icon {
                    Some(img) if sc > 0.8 => g.image(img, cx, r.y() + (46.0 * sc) as i32),
                    _ => gamepad_glyph(g, cx, r.y() + (44.0 * sc) as i32, theme::BORDER),
                }
                let npx = qpx(18.0 * sc);
                let name = fit(t(lang, "ra_menu"), r.width() as i32 - 12, npx, Weight::Bold);
                g.text_center(&name, cx, r.bottom() - (34.0 * sc) as i32, npx, Weight::Bold, fg);
            }
        }
    });

    // Caption for the console facing you.
    match app.library.get(app.games_sys) {
        Some(sg) => {
            let k = sg.games.len();
            let sub = format!("{k} {}", t(lang, if k == 1 { "game_one" } else { "game_many" }));
            ring_caption(g, lay, sg.sys.name(lang), &sub);
        }
        None => ring_caption(g, lay, t(lang, "ra_menu"), t(lang, "ra_menu_sub")),
    }
}

fn game_list(g: &mut Gfx, app: &App, lay: &Layout) {
    backdrop(g, lay);
    let lang = app.cfg.ui.language;
    hint_bar(g, lay, &[("B", t(lang, "back")), ("A", t(lang, "play")), ("<>", t(lang, "turn")), ("^v", "x5")]);
    let s = lay.safe;
    let Some(sg) = app.library.get(app.games_sys) else { return };

    // Title with the console badge and position.
    let c = rgb(sg.sys.rgb);
    let bw = text_width(sg.sys.badge, 18, Weight::Bold) + 20;
    g.glossy(Rect::new(s.x(), s.y() + 2, bw as u32, 30), 10, mix(c, Color::RGB(255, 255, 255), 0.25), c);
    g.text_center(sg.sys.badge, s.x() + bw / 2, s.y() + 6, 18, Weight::Bold, theme::ON_ACCENT);
    g.text(sg.sys.name(lang), s.x() + bw + 12, s.y(), 28, Weight::Bold, theme::TEXT);
    let pos = format!("{} / {}", app.games_sel + 1, sg.games.len());
    g.text_right(&pos, s.right(), s.y() + 8, 18, Weight::Regular, theme::TEXT_SOFT);

    let light = mix(c, Color::RGB(255, 255, 255), 0.25);
    let (gx, gy, _, gry) = ring_geometry(lay);
    let games_geo = (gx, gy, s.width() as i32 / 2 - 30, gry);
    let mode = RingMode::Arc { slots: 12.0, max_angle: std::f32::consts::PI * 0.56 };
    ring(g, sg.games.len(), app.game_view, mode, games_geo, (150, 130), &mut |g, i, r, sc, front| {
        ring_card(g, r, sc, front);
        let game = &sg.games[i];
        // Coloured band with the file type, then the title.
        let band = Rect::new(r.x() + (8.0 * sc) as i32, r.y() + (8.0 * sc) as i32, r.width() - (16.0 * sc) as u32, (26.0 * sc) as u32);
        g.glossy(band, (10.0 * sc) as i32, light, c);
        let bpx = qpx(14.0 * sc);
        g.text_center(&game.ext, band.center().x(), band.y() + (band.height() as i32 - bpx as i32) / 2 - 1, bpx, Weight::Bold, theme::ON_ACCENT);
        let px = qpx(18.0 * sc);
        let fg = if front { theme::ACCENT_DARK } else { theme::TEXT };
        let lines = wrap(&game.name, r.width() as i32 - (16.0 * sc) as i32, px, Weight::Bold, 3);
        let lh = px as i32 + 4;
        let top = band.bottom() + ((r.bottom() - band.bottom()) - lh * lines.len() as i32) / 2;
        for (k, line) in lines.iter().enumerate() {
            g.text_center(line, r.center().x(), top + k as i32 * lh, px, Weight::Bold, fg);
        }
    });

    if let Some(game) = sg.games.get(app.games_sel) {
        ring_caption(g, lay, &game.name, &format!("{} · {}", sg.sys.badge, game.ext));
    }
}

// ---------------------------------------------------------------- settings

fn settings(g: &mut Gfx, app: &App, lay: &Layout, now: Instant) {
    backdrop(g, lay);
    let lang = app.cfg.ui.language;
    hint_bar(g, lay, &[("B", t(lang, "back")), ("A", t(lang, "select")), ("<>", t(lang, "change"))]);
    title(g, lay, t(lang, "settings"));

    let s = lay.safe;
    let area = Rect::new(s.x() - 8, s.y() + 44, s.width() + 16, (s.bottom() - BAR_H - 8 - (s.y() + 44)) as u32);
    const ROW: i32 = 44;
    const HEAD: i32 = 30;
    let heights: Vec<i32> = ITEMS.iter().map(|i| if i.kind() == Kind::Header { HEAD } else { ROW }).collect();
    let total: i32 = heights.iter().sum();
    let sel_top: i32 = heights[..app.settings_sel].iter().sum();
    let area_h = area.height() as i32;
    // Keep the selection around the middle, without scrolling past the ends.
    let scroll = (sel_top - area_h / 2 + ROW / 2).clamp(0, (total - area_h).max(0));

    g.canvas.set_clip_rect(area);
    let mut y = area.y() - scroll;
    for (i, item) in ITEMS.iter().enumerate() {
        let h = heights[i];
        if y + h >= area.y() && y <= area.bottom() {
            settings_row(g, app, *item, i == app.settings_sel, Rect::new(s.x(), y, s.width(), h as u32), now);
        }
        y += h;
    }
    g.canvas.set_clip_rect(None);

    // Scroll position indicator.
    if total > area_h {
        let track = Rect::new(s.right() + 3, area.y() + 4, 4, (area_h - 8) as u32);
        g.fill_round(track, 2, Color::RGBA(150, 165, 180, 70));
        let th = ((area_h - 8) * area_h / total).max(20);
        let ty = track.y() + (track.height() as i32 - th) * scroll / (total - area_h).max(1);
        g.fill_round(Rect::new(track.x(), ty, 4, th as u32), 2, theme::ACCENT);
    }
}

fn settings_row(g: &mut Gfx, app: &App, item: Item, selected: bool, r: Rect, now: Instant) {
    let lang = app.cfg.ui.language;
    if let Item::Header(_) = item {
        g.text(item.label(lang), r.x() + 4, r.y() + 6, 18, Weight::Bold, theme::ACCENT_DARK);
        return;
    }
    let pill = Rect::new(r.x(), r.y() + 4, r.width(), r.height() - 8);
    let (fg, soft) = if selected {
        g.glossy(pill, 18, theme::GLOSS_TOP, theme::GLOSS_BOTTOM);
        (theme::ON_ACCENT, theme::ON_ACCENT)
    } else {
        g.glass(pill, 18);
        (theme::TEXT, theme::TEXT_SOFT)
    };
    let ty = pill.y() + (pill.height() as i32 - 22) / 2 - 1;
    let value = app.value_text(item, now);
    let right = pill.right() - 16;
    let mut label_max = pill.width() as i32 - 32;

    match item.kind() {
        Kind::Toggle if matches!(item, Item::BootStart) && app.boot_enabled.is_none() => {
            label_max -= text_width(&value, 18, Weight::Regular) + 12;
            g.text_right(&value, right, ty + 2, 18, Weight::Regular, soft);
        }
        Kind::Toggle if !matches!(item, Item::ClockFmt) => {
            // Switch: glossy when on, frosted when off, white knob.
            let on = match item {
                Item::AutoOpen => app.cfg.spotify.auto_open,
                Item::BootStart => app.boot_enabled.unwrap_or(false),
                _ => false,
            };
            let sw = Rect::new(right - 50, pill.center().y() - 12, 50, 24);
            if on && !selected {
                g.glossy(sw, 12, theme::GLOSS_TOP, theme::GLOSS_BOTTOM);
            } else if on {
                g.fill_round(sw, 12, Color::RGBA(255, 255, 255, 90));
                g.stroke_round(sw, 12, Color::RGBA(255, 255, 255, 200));
            } else {
                g.fill_round_grad(sw, 12, Color::RGBA(190, 200, 212, 200), Color::RGBA(215, 222, 230, 200));
            }
            let kx = if on { sw.right() - 12 } else { sw.x() + 12 };
            g.fill_circle(kx, sw.center().y() + 1, 10, Color::RGBA(20, 40, 70, 40));
            g.fill_circle(kx, sw.center().y(), 9, theme::ON_ACCENT);
            label_max -= 62;
        }
        Kind::Info => {
            let v = fit(&value, (pill.width() as i32) / 2, 20, Weight::Regular);
            label_max -= text_width(&v, 20, Weight::Regular) + 16;
            g.text_right(&v, right, ty + 1, 20, Weight::Regular, soft);
        }
        Kind::Action => {
            if !value.is_empty() {
                let c = if selected { theme::ON_ACCENT } else { theme::WARN };
                label_max -= text_width(&value, 18, Weight::Bold) + 12;
                g.text_right(&value, right, ty + 2, 18, Weight::Bold, c);
            }
        }
        _ => {
            // Choice (and 12/24 h): value, with arrows when selected.
            let v = if selected { format!("<  {value}  >") } else { value };
            label_max -= text_width(&v, 20, Weight::Bold) + 16;
            g.text_right(&v, right, ty + 1, 20, Weight::Bold, fg);
        }
    }
    let label = fit(item.label(lang), label_max, 21, Weight::Regular);
    g.text(&label, pill.x() + 16, ty, 21, Weight::Regular, fg);
}

// ---------------------------------------------------------------- ambient

/// Idle step 2: dim thin clock on black that drifts slowly so nothing stays put.
fn ambient(g: &mut Gfx, app: &App, lay: &Layout, now: Instant) {
    g.clear(theme::AMBIENT_BG);
    let s = lay.safe;
    let (text, _) = clock_text(app);
    let px = 104;
    let tw = text_width(&text, px, Weight::Light);
    let th = px as i32;
    let t = now.duration_since(app.started).as_secs_f32();
    let fx = 0.5 + 0.5 * (t / 37.0).sin();
    let fy = 0.5 + 0.5 * (t / 53.0).cos();
    let x = s.x() + ((s.width() as i32 - tw) as f32 * fx) as i32;
    let y = s.y() + ((s.height() as i32 - th) as f32 * fy) as i32;
    g.text(&text, x, y, px, Weight::Light, theme::AMBIENT_TEXT);
}
