//! Animated backgrounds for the Clock app, all computed from simple maths
//! in the white-and-glass palette. Chosen in Settings (ui.clock_style).
//!
//! Cost: Plasma is computed at 160x120 and scaled up with smoothing; the other
//! styles draw a few hundred lines/rects. The Clock runs at 30 fps only while
//! an animated style is on screen.

use crate::config::ClockStyle;
use crate::render::{paint_backdrop, theme, Gfx, Layout};
use sdl2::pixels::Color;
use sdl2::rect::Rect;
use std::f32::consts::TAU;

const PLASMA_W: u32 = 160;
const PLASMA_H: u32 = 120;

/// Draws the animated background for `style` at time `t` (seconds).
pub fn background(g: &mut Gfx, lay: &Layout, style: ClockStyle, t: f32) {
    match style {
        ClockStyle::Glass => static_backdrop(g, lay),
        ClockStyle::Plasma => plasma(g, t),
        ClockStyle::Waves => waves(g, lay, t),
        ClockStyle::Retro => retro(g, lay, t),
        ClockStyle::Spiro => spiro(g, lay, t),
    }
}

fn static_backdrop(g: &mut Gfx, lay: &Layout) {
    let (w, h) = (lay.w as u32, lay.h as u32);
    g.backdrop(2, w, h, || paint_backdrop(w, h, theme::BG_TOP, theme::BG_BOTTOM, &[]));
}

// ---------------------------------------------------------------- plasma

/// Pastel plasma: sum of four sine fields mapped onto white / sky / lavender / mint.
pub fn plasma_pixels(t: f32) -> Vec<u8> {
    let mut px = vec![0u8; (PLASMA_W * PLASMA_H * 4) as usize];
    let (cx, cy) = (80.0 + 40.0 * (t * 0.31).sin(), 60.0 + 30.0 * (t * 0.23).cos());
    for y in 0..PLASMA_H {
        for x in 0..PLASMA_W {
            let (xf, yf) = (x as f32, y as f32);
            let d = ((xf - cx).powi(2) + (yf - cy).powi(2)).sqrt();
            let v = (xf * 0.055 + t * 0.6).sin()
                + (yf * 0.07 - t * 0.45).sin()
                + ((xf + yf) * 0.035 + t * 0.3).sin()
                + (d * 0.075 - t * 0.8).sin();
            let v = v * 0.125 + 0.5; // 0..1
            // Cosine palette kept pastel: everything stays above ~180.
            let r = 228.0 + 27.0 * (TAU * (v + 0.00)).cos();
            let gg = 232.0 + 23.0 * (TAU * (v + 0.15)).cos();
            let b = 246.0 + 9.0 * (TAU * (v + 0.35)).cos();
            let i = ((y * PLASMA_W + x) * 4) as usize;
            px[i] = r as u8;
            px[i + 1] = gg as u8;
            px[i + 2] = b as u8;
            px[i + 3] = 255;
        }
    }
    px
}

fn plasma(g: &mut Gfx, t: f32) {
    let px = plasma_pixels(t);
    g.stream(PLASMA_W, PLASMA_H, &px);
}

// ---------------------------------------------------------------- waves

/// Translucent ribbons: each is two summed sines drifting at different speeds.
fn waves(g: &mut Gfx, lay: &Layout, t: f32) {
    static_backdrop(g, lay);
    let ribbons: [(f32, f32, f32, f32, f32, Color, i32); 5] = [
        // base y, amplitude, wavelength k, speed, phase, colour, thickness
        (0.62, 34.0, 0.012, 0.50, 0.0, Color::RGBA(45, 180, 232, 70), 10),
        (0.66, 26.0, 0.016, -0.35, 1.7, Color::RGBA(120, 210, 245, 90), 6),
        (0.70, 40.0, 0.009, 0.25, 3.1, Color::RGBA(160, 170, 240, 60), 14),
        (0.58, 18.0, 0.021, 0.65, 4.4, Color::RGBA(90, 200, 220, 80), 4),
        (0.74, 30.0, 0.011, -0.55, 5.2, Color::RGBA(45, 160, 230, 50), 8),
    ];
    for (base, amp, k, speed, phase, color, thick) in ribbons {
        let y_of = |x: f32| {
            lay.h as f32 * base
                + amp * (x * k + t * speed + phase).sin()
                + amp * 0.4 * (x * k * 2.3 - t * speed * 1.4 + phase * 0.5).sin()
        };
        let step = 6;
        let mut x = -step;
        while x < lay.w + step {
            let (x0, x1) = (x as f32, (x + step) as f32);
            g.line(x, y_of(x0) as i32, x + step, y_of(x1) as i32, thick, color);
            x += step;
        }
    }
}

// ---------------------------------------------------------------- retro

/// Light synthwave: sky gradient, banded sun, perspective grid scrolling forward.
fn retro(g: &mut Gfx, lay: &Layout, t: f32) {
    let (w, h) = (lay.w, lay.h);
    let horizon = (h as f32 * 0.62) as i32;
    let (wu, hu) = (w as u32, h as u32);
    g.backdrop(3, wu, hu, || {
        // Sky: white to pale blue above the horizon; floor: pale to light blue.
        let mut px = paint_backdrop(wu, hu, Color::RGB(255, 255, 255), Color::RGB(206, 230, 248), &[]);
        for y in horizon as u32..hu {
            let f = (y - horizon as u32) as f32 / (hu - horizon as u32) as f32;
            for x in 0..wu {
                let i = ((y * wu + x) * 4) as usize;
                px[i] = (236.0 - 30.0 * f) as u8;
                px[i + 1] = (242.0 - 20.0 * f) as u8;
                px[i + 2] = (250.0 - 6.0 * f) as u8;
            }
        }
        px
    });

    // Sun: rows coloured peach -> pink, with gaps that widen toward the bottom.
    let (sx, sr) = (w / 2, 88);
    for dy in -sr..0 {
        let y = horizon + dy;
        let depth = (dy + sr) as f32 / sr as f32; // 0 top .. 1 horizon
        let band = 10.0 - 6.0 * depth;
        let phase = ((dy as f32 - t * 8.0).rem_euclid(band)) / band;
        if depth > 0.35 && phase < 0.18 + 0.3 * depth {
            continue;
        }
        let half = ((sr * sr - dy * dy) as f32).sqrt() as i32;
        let c = Color::RGBA(
            (255.0 - 10.0 * depth) as u8,
            (200.0 - 60.0 * depth) as u8,
            (140.0 + 40.0 * depth) as u8,
            235,
        );
        g.fill(Rect::new(sx - half, y, (2 * half) as u32, 1), c);
    }

    // Horizon line.
    g.fill(Rect::new(0, horizon, w as u32, 2), Color::RGBA(45, 160, 230, 200));

    // Grid: camera at height 1, focal length f; lines on the floor plane.
    let f = h as f32 * 0.9;
    let depth_px = (h - horizon) as f32;
    let spacing = 1.0;
    let scroll = (t * 1.2).rem_euclid(spacing);
    // Horizontal lines (constant z), moving toward the viewer.
    for n in 0..16 {
        let z = 1.0 + n as f32 * spacing - scroll;
        if z <= 0.2 {
            continue;
        }
        let y = horizon + (f / z).min(depth_px) as i32;
        if y >= h {
            continue;
        }
        let a = (20.0 + 210.0 * ((y - horizon) as f32 / depth_px).powf(0.7)) as u8;
        g.fill(Rect::new(0, y, w as u32, 1 + (y - horizon) as u32 / 90), Color::RGBA(45, 160, 230, a));
    }
    // Lines converging on the vanishing point.
    for i in -14..=14 {
        let xw = i as f32 * 0.9;
        let (z_near, z_far) = (f / depth_px, 16.0);
        let x0 = w / 2 + (xw * f / z_near) as i32;
        let x1 = w / 2 + (xw * f / z_far) as i32;
        let y0 = h;
        let y1 = horizon + (f / z_far) as i32;
        g.line(x0, y0, x1, y1, 2, Color::RGBA(120, 140, 235, 120));
    }
}

// ---------------------------------------------------------------- spirograph

/// Hypotrochoid drawn with a fading trail; its shape slowly morphs.
fn spiro(g: &mut Gfx, lay: &Layout, t: f32) {
    static_backdrop(g, lay);
    let (cx, cy) = (lay.w as f32 / 2.0, lay.h as f32 * 0.46);
    let big_r = 5.0;
    let small_r = 3.0 + 0.4 * (t * 0.05).sin();
    let d = 4.0 + 1.5 * (t * 0.11).sin();
    let scale = lay.h as f32 * 0.068;
    let rot = t * 0.08;
    let head = t * 1.6;
    let n = 1600;
    let mut prev: Option<(i32, i32)> = None;
    for i in 0..n {
        let th = head - (n - i) as f32 * 0.03;
        let k = (big_r - small_r) / small_r;
        let x = (big_r - small_r) * th.cos() + d * (k * th).cos();
        let y = (big_r - small_r) * th.sin() - d * (k * th).sin();
        let (xr, yr) = (x * rot.cos() - y * rot.sin(), x * rot.sin() + y * rot.cos());
        let p = ((cx + xr * scale) as i32, (cy + yr * scale) as i32);
        if let Some(q) = prev {
            let age = i as f32 / n as f32; // 0 old .. 1 new
            let c = Color::RGBA(
                (45.0 + 110.0 * (1.0 - age)) as u8,
                (180.0 - 20.0 * (1.0 - age)) as u8,
                (232.0 + 10.0 * (1.0 - age)).min(255.0) as u8,
                (35.0 + 200.0 * age * age) as u8,
            );
            g.line(q.0, q.1, p.0, p.1, if age > 0.9 { 5 } else { 3 }, c);
        }
        prev = Some(p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plasma_stays_pastel() {
        let px = plasma_pixels(12.3);
        assert_eq!(px.len(), (PLASMA_W * PLASMA_H * 4) as usize);
        // Light colours only, so the clock stays readable.
        assert!(px.chunks_exact(4).all(|p| p[0] >= 190 && p[1] >= 200 && p[2] >= 230));
    }
}
