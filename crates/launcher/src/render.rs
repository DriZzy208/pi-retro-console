//! Graphics layer: smooth rounded font (fontdue, glyphs cached as textures),
//! rounded shapes, the Wii-inspired theme and the overscan-safe layout.
//!
//! CRT rules: 640x480 logical, important text 22px or more, high contrast,
//! content inside the safe area.
//!
//! Textures use sdl2's `unsafe_textures` feature (no lifetimes). They belong to
//! the renderer and are freed with it when `Gfx` is dropped (before an
//! external app takes the screen), so the glyph cache can never outlive it.

use crate::art::Art;
use fontdue::{Font, FontSettings};
use sdl2::pixels::{Color, PixelFormatEnum};
use sdl2::rect::Rect;
use sdl2::render::{BlendMode, Canvas, Texture, TextureCreator};
use sdl2::video::{Window, WindowContext};
use std::collections::HashMap;
use std::sync::OnceLock;

pub mod theme {
    use sdl2::pixels::Color;
    // White and glass palette.
    pub const BG_TOP: Color = Color::RGB(255, 255, 255);
    pub const BG_BOTTOM: Color = Color::RGB(226, 233, 240);
    pub const TILE: Color = Color::RGB(250, 251, 252);
    pub const BORDER: Color = Color::RGB(190, 199, 208);
    pub const GLASS_TOP: Color = Color::RGBA(255, 255, 255, 215);
    pub const GLASS_BOTTOM: Color = Color::RGBA(246, 249, 252, 165);
    pub const GLASS_EDGE: Color = Color::RGBA(150, 165, 180, 90);
    pub const GLASS_SHINE: Color = Color::RGBA(255, 255, 255, 120);
    pub const SHADOW: Color = Color::RGBA(40, 60, 90, 26);
    pub const GLOSS_TOP: Color = Color::RGB(120, 214, 248);
    pub const GLOSS_BOTTOM: Color = Color::RGB(22, 158, 222);
    pub const TEXT: Color = Color::RGB(78, 84, 92);
    pub const TEXT_SOFT: Color = Color::RGB(132, 140, 150);
    pub const ACCENT: Color = Color::RGB(45, 180, 232);
    pub const ACCENT_DARK: Color = Color::RGB(20, 140, 200);
    pub const ON_ACCENT: Color = Color::RGB(255, 255, 255);
    pub const OK: Color = Color::RGB(90, 190, 110);
    pub const WARN: Color = Color::RGB(232, 120, 60);
    // Idle screens stay dark (burn-in, power).
    pub const AMBIENT_BG: Color = Color::RGB(0, 0, 0);
    pub const AMBIENT_TEXT: Color = Color::RGB(95, 100, 108);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Weight {
    /// Thin, for big clock digits.
    Light,
    Regular,
    Bold,
}

fn fonts() -> &'static [Font; 3] {
    static FONTS: OnceLock<[Font; 3]> = OnceLock::new();
    FONTS.get_or_init(|| {
        let load =
            |bytes: &[u8]| Font::from_bytes(bytes, FontSettings::default()).expect("bundled font");
        [
            load(include_bytes!(
                "../../../assets/fonts/MPLUSRounded1c-Light.ttf"
            )),
            load(include_bytes!(
                "../../../assets/fonts/MPLUSRounded1c-Medium.ttf"
            )),
            load(include_bytes!(
                "../../../assets/fonts/MPLUSRounded1c-ExtraBold.ttf"
            )),
        ]
    })
}

fn font(w: Weight) -> &'static Font {
    match w {
        Weight::Light => &fonts()[0],
        Weight::Regular => &fonts()[1],
        Weight::Bold => &fonts()[2],
    }
}

/// A soft light spot painted into the backdrop.
#[derive(Clone, Copy)]
pub struct Blob {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub color: Color,
    /// 0..1, opacity at the centre.
    pub strength: f32,
}

/// Paints a backdrop on the CPU: vertical gradient plus blurred blobs with a
/// smooth falloff (true soft edges, which rect fills can't do). Done once per
/// look and cached as a texture, so it costs nothing per frame.
pub fn paint_backdrop(w: u32, h: u32, top: Color, bottom: Color, blobs: &[Blob]) -> Vec<u8> {
    let mut px = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let t = y as f32 / (h - 1).max(1) as f32;
        let base = [
            top.r as f32 + (bottom.r as f32 - top.r as f32) * t,
            top.g as f32 + (bottom.g as f32 - top.g as f32) * t,
            top.b as f32 + (bottom.b as f32 - top.b as f32) * t,
        ];
        for x in 0..w {
            let mut c = base;
            for b in blobs {
                let d = ((x as f32 - b.x).powi(2) + (y as f32 - b.y).powi(2)).sqrt() / b.radius;
                if d < 1.0 {
                    // Smoothstep falloff: bright centre, invisible edge.
                    let f = 1.0 - d;
                    let a = b.strength * f * f * (3.0 - 2.0 * f);
                    c[0] += (b.color.r as f32 - c[0]) * a;
                    c[1] += (b.color.g as f32 - c[1]) * a;
                    c[2] += (b.color.b as f32 - c[2]) * a;
                }
            }
            let i = ((y * w + x) * 4) as usize;
            px[i] = c[0] as u8;
            px[i + 1] = c[1] as u8;
            px[i + 2] = c[2] as u8;
            px[i + 3] = 255;
        }
    }
    px
}

/// Horizontal advance of `s` in pixels. Pure (no SDL), so it's testable.
pub fn text_width(s: &str, px: u32, w: Weight) -> i32 {
    let f = font(w);
    s.chars()
        .map(|c| f.metrics(c, px as f32).advance_width)
        .sum::<f32>()
        .round() as i32
}

/// Shorten `s` with "..." so it fits in `max_px`.
pub fn fit(s: &str, max_px: i32, px: u32, w: Weight) -> String {
    if text_width(s, px, w) <= max_px {
        return s.to_string();
    }
    let mut out: Vec<char> = s.chars().collect();
    while !out.is_empty() {
        out.pop();
        let candidate: String = out.iter().collect::<String>().trim_end().to_string() + "...";
        if text_width(&candidate, px, w) <= max_px {
            return candidate;
        }
    }
    String::new()
}

/// Word-wrap into at most `max_lines` lines; the last one gets "..." if needed.
pub fn wrap(s: &str, max_px: i32, px: u32, w: Weight, max_lines: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        let cand = if cur.is_empty() {
            word.to_string()
        } else {
            format!("{cur} {word}")
        };
        if text_width(&cand, px, w) <= max_px || cur.is_empty() {
            cur = cand;
        } else {
            lines.push(std::mem::replace(&mut cur, word.to_string()));
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    if lines.len() > max_lines {
        let rest = lines[max_lines - 1..].join(" ");
        lines.truncate(max_lines - 1);
        lines.push(rest);
    }
    lines.into_iter().map(|l| fit(&l, max_px, px, w)).collect()
}

fn lerp8(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t).round() as u8
}

/// Horizontal inset of a rounded corner on row `dy` of a shape `h` tall.
fn corner_inset(rad: i32, dy: i32, h: i32) -> i32 {
    let from_edge = if dy < rad {
        rad - dy - 1
    } else if dy >= h - rad {
        dy - (h - rad)
    } else {
        return 0;
    };
    rad - ((rad * rad - from_edge * from_edge).max(0) as f32)
        .sqrt()
        .round() as i32
}

pub fn fmt_ms(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color::RGB(l(a.r, b.r), l(a.g, b.g), l(a.b, b.b))
}

pub fn rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::RGB(r, g, b)
}

/// Area that is safe from CRT overscan.
#[derive(Debug, Clone, Copy)]
pub struct Layout {
    pub w: i32,
    pub h: i32,
    pub safe: Rect,
}

impl Layout {
    pub fn new(w: u32, h: u32, safe_pct: f32) -> Self {
        let mx = (w as f32 * safe_pct / 100.0) as i32;
        let my = (h as f32 * safe_pct / 100.0) as i32;
        Self {
            w: w as i32,
            h: h as i32,
            safe: Rect::new(
                mx,
                my,
                (w as i32 - 2 * mx) as u32,
                (h as i32 - 2 * my) as u32,
            ),
        }
    }
}

struct Glyph {
    tex: Option<Texture>,
    w: u32,
    h: u32,
    xmin: i32,
    ymin: i32,
    advance: f32,
}

pub struct Gfx {
    pub canvas: Canvas<Window>,
    tc: TextureCreator<WindowContext>,
    glyphs: HashMap<(Weight, char, u32), Glyph>,
    cover: Option<(u64, Texture)>,
    images: HashMap<u64, Texture>,
    backdrop: Option<(u64, Texture)>,
    stream: Option<(u32, u32, Texture)>,
}

impl Gfx {
    pub fn new(canvas: Canvas<Window>) -> Self {
        let tc = canvas.texture_creator();
        Self {
            canvas,
            tc,
            glyphs: HashMap::new(),
            cover: None,
            images: HashMap::new(),
            backdrop: None,
            stream: None,
        }
    }

    pub fn clear(&mut self, c: Color) {
        self.canvas.set_draw_color(c);
        self.canvas.clear();
    }

    pub fn present(&mut self) {
        self.canvas.present();
    }

    // ---------- shapes ----------

    pub fn fill(&mut self, r: Rect, c: Color) {
        self.set_color(c);
        let _ = self.canvas.fill_rect(r);
    }

    fn set_color(&mut self, c: Color) {
        self.canvas.set_blend_mode(if c.a < 255 {
            BlendMode::Blend
        } else {
            BlendMode::None
        });
        self.canvas.set_draw_color(c);
    }

    /// Filled rounded rectangle (scanline corners, no anti-aliasing: the CRT
    /// softens edges anyway).
    pub fn fill_round(&mut self, r: Rect, radius: i32, c: Color) {
        let rad = radius
            .min(r.width() as i32 / 2)
            .min(r.height() as i32 / 2)
            .max(0);
        self.set_color(c);
        let (x, y, w, h) = (r.x(), r.y(), r.width() as i32, r.height() as i32);
        let mut rows = Vec::with_capacity((2 * rad + 1) as usize);
        for dy in 0..rad {
            let yy = rad - dy - 1;
            let inset = rad - ((rad * rad - yy * yy) as f32).sqrt().round() as i32;
            let lw = (w - 2 * inset).max(0) as u32;
            rows.push(Rect::new(x + inset, y + dy, lw, 1));
            rows.push(Rect::new(x + inset, y + h - 1 - dy, lw, 1));
        }
        rows.push(Rect::new(x, y + rad, w as u32, (h - 2 * rad).max(0) as u32));
        let _ = self.canvas.fill_rects(&rows);
    }

    /// Paint the 4 corners outside a rounded shape in `bg` (rounds an image).
    pub fn mask_corners(&mut self, r: Rect, radius: i32, bg: Color) {
        self.set_color(bg);
        let (x, y, w, h) = (r.x(), r.y(), r.width() as i32, r.height() as i32);
        let mut rows = Vec::new();
        for dy in 0..radius {
            let yy = radius - dy - 1;
            let inset = radius - ((radius * radius - yy * yy) as f32).sqrt().round() as i32;
            if inset <= 0 {
                continue;
            }
            for row in [y + dy, y + h - 1 - dy] {
                rows.push(Rect::new(x, row, inset as u32, 1));
                rows.push(Rect::new(x + w - inset, row, inset as u32, 1));
            }
        }
        let _ = self.canvas.fill_rects(&rows);
    }

    pub fn fill_circle(&mut self, cx: i32, cy: i32, radius: i32, c: Color) {
        self.fill_round(
            Rect::new(
                cx - radius,
                cy - radius,
                (2 * radius) as u32,
                (2 * radius) as u32,
            ),
            radius,
            c,
        );
    }

    pub fn ring(&mut self, cx: i32, cy: i32, radius: i32, t: i32, c: Color, inner: Color) {
        self.fill_circle(cx, cy, radius, c);
        self.fill_circle(cx, cy, radius - t, inner);
    }

    /// Rounded rectangle with a vertical gradient (alpha supported).
    pub fn fill_round_grad(&mut self, r: Rect, radius: i32, top: Color, bottom: Color) {
        let h = r.height() as i32;
        let w = r.width() as i32;
        let rad = radius.min(w / 2).min(h / 2).max(0);
        for dy in 0..h {
            let t = dy as f32 / (h - 1).max(1) as f32;
            let c = Color::RGBA(
                lerp8(top.r, bottom.r, t),
                lerp8(top.g, bottom.g, t),
                lerp8(top.b, bottom.b, t),
                lerp8(top.a, bottom.a, t),
            );
            let inset = corner_inset(rad, dy, h);
            self.set_color(c);
            let _ = self.canvas.fill_rect(Rect::new(
                r.x() + inset,
                r.y() + dy,
                (w - 2 * inset).max(0) as u32,
                1,
            ));
        }
    }

    /// 1px outline of a rounded rectangle (alpha supported).
    pub fn stroke_round(&mut self, r: Rect, radius: i32, c: Color) {
        let h = r.height() as i32;
        let w = r.width() as i32;
        let rad = radius.min(w / 2).min(h / 2).max(0);
        self.set_color(c);
        if h < 2 || w < 2 {
            return;
        }
        // Each row draws from its own edge up to the farthest edge of the
        // rows above and below, so the outline is closed with no gaps and
        // exactly covers the body's outermost pixels (no white specks).
        let edge = |dy: i32| {
            if dy < 0 || dy >= h {
                rad
            } else {
                corner_inset(rad, dy, h)
            }
        };
        let mut rects = Vec::with_capacity(2 * h as usize);
        for dy in 0..h {
            let a = edge(dy);
            if dy == 0 || dy == h - 1 {
                rects.push(Rect::new(
                    r.x() + a,
                    r.y() + dy,
                    (w - 2 * a).max(1) as u32,
                    1,
                ));
                continue;
            }
            let reach = edge(dy - 1).max(edge(dy + 1)).max(a + 1);
            let len = (reach - a) as u32;
            rects.push(Rect::new(r.x() + a, r.y() + dy, len, 1));
            rects.push(Rect::new(r.x() + w - a - len as i32, r.y() + dy, len, 1));
        }
        let _ = self.canvas.fill_rects(&rects);
    }

    /// Solid ring of thickness `t` following a rounded rectangle (no gaps
    /// between nested curves, unlike stacking 1px outlines).
    pub fn ring_round(&mut self, r: Rect, radius: i32, t: i32, c: Color) {
        let h = r.height() as i32;
        let w = r.width() as i32;
        let rad = radius.min(w / 2).min(h / 2).max(0);
        let (ih, irad) = (h - 2 * t, (rad - t).max(0));
        self.set_color(c);
        let mut rects = Vec::with_capacity(2 * h as usize);
        for dy in 0..h {
            let outer = corner_inset(rad, dy, h);
            if dy < t || dy >= h - t {
                rects.push(Rect::new(
                    r.x() + outer,
                    r.y() + dy,
                    (w - 2 * outer).max(1) as u32,
                    1,
                ));
                continue;
            }
            // Reach the inner edge of this row and its neighbours: closed ring.
            let inner = |d: i32| t + corner_inset(irad, (d - t).clamp(0, ih - 1), ih);
            let reach = inner(dy)
                .max(inner(dy - 1).min(inner(dy + 1)))
                .max(outer + 1);
            let len = (reach - outer) as u32;
            rects.push(Rect::new(r.x() + outer, r.y() + dy, len, 1));
            rects.push(Rect::new(
                r.x() + w - outer - len as i32,
                r.y() + dy,
                len,
                1,
            ));
        }
        let _ = self.canvas.fill_rects(&rects);
    }

    /// Frosted-glass panel: soft shadow, translucent white body, shine on
    /// the upper half and a thin edge.
    pub fn glass(&mut self, r: Rect, radius: i32) {
        let sh = Rect::new(r.x() + 1, r.y() + 4, r.width(), r.height());
        self.fill_round(sh, radius, theme::SHADOW);
        self.fill_round_grad(r, radius, theme::GLASS_TOP, theme::GLASS_BOTTOM);
        let shine = Rect::new(
            r.x() + 3,
            r.y() + 3,
            r.width().saturating_sub(6),
            r.height() * 2 / 5,
        );
        self.fill_round_grad(
            shine,
            (radius - 3).max(0),
            theme::GLASS_SHINE,
            Color::RGBA(255, 255, 255, 0),
        );
        self.stroke_round(r, radius, theme::GLASS_EDGE);
    }

    /// Glossy coloured pill/badge (selection, buttons).
    pub fn glossy(&mut self, r: Rect, radius: i32, top: Color, bottom: Color) {
        self.fill_round_grad(r, radius, top, bottom);
        let shine = Rect::new(
            r.x() + 2,
            r.y() + 2,
            r.width().saturating_sub(4),
            r.height() / 2,
        );
        self.fill_round_grad(
            shine,
            (radius - 2).max(0),
            Color::RGBA(255, 255, 255, 110),
            Color::RGBA(255, 255, 255, 25),
        );
        self.stroke_round(r, radius, Color::RGBA(0, 80, 140, 70));
    }

    /// Full-screen backdrop, painted once per `key` and cached.
    pub fn backdrop(&mut self, key: u64, w: u32, h: u32, paint: impl FnOnce() -> Vec<u8>) {
        if self.backdrop.as_ref().map(|(k, _)| *k) != Some(key) {
            if let Some((_, old)) = self.backdrop.take() {
                // SAFETY: belongs to this live renderer.
                unsafe { old.destroy() };
            }
            let Ok(mut tex) = self.tc.create_texture_static(PixelFormatEnum::RGBA32, w, h) else {
                return;
            };
            if tex.update(None, &paint(), (w * 4) as usize).is_err() {
                return;
            }
            self.backdrop = Some((key, tex));
        }
        if let Some((_, t)) = &self.backdrop {
            let _ = self.canvas.copy(t, None, None);
        }
    }

    /// Upload a small, per-frame image and stretch it over the whole screen
    /// with smoothing (used by the plasma clock).
    pub fn stream(&mut self, w: u32, h: u32, rgba: &[u8]) {
        if self.stream.as_ref().map(|(sw, sh, _)| (*sw, *sh)) != Some((w, h)) {
            if let Some((_, _, old)) = self.stream.take() {
                // SAFETY: belongs to this live renderer.
                unsafe { old.destroy() };
            }
            sdl2::hint::set("SDL_RENDER_SCALE_QUALITY", "1");
            let tex = self
                .tc
                .create_texture_streaming(PixelFormatEnum::RGBA32, w, h);
            sdl2::hint::set("SDL_RENDER_SCALE_QUALITY", "0");
            let Ok(tex) = tex else { return };
            self.stream = Some((w, h, tex));
        }
        if let Some((_, _, t)) = self.stream.as_mut() {
            if t.update(None, rgba, (w * 4) as usize).is_ok() {
                let _ = self.canvas.copy(t, None, None);
            }
        }
    }

    /// Text filled with horizontal colour bands (chrome / retro look).
    pub fn text_bands(&mut self, s: &str, x: i32, y: i32, px: u32, w: Weight, bands: &[Color]) {
        let m = font(w).horizontal_line_metrics(px as f32);
        let (asc, desc) = m
            .map(|m| (m.ascent, m.descent))
            .unwrap_or((px as f32 * 0.8, -(px as f32) * 0.2));
        let top = y as f32 + asc * 0.12;
        let height = asc - desc - asc * 0.12;
        let width = text_width(s, px, w).max(1) as u32;
        let n = bands.len().max(1);
        for (i, c) in bands.iter().enumerate() {
            let y0 = (top + height * i as f32 / n as f32) as i32;
            let y1 = (top + height * (i + 1) as f32 / n as f32).ceil() as i32;
            self.canvas
                .set_clip_rect(Rect::new(x - 4, y0, width + 8, (y1 - y0).max(1) as u32));
            self.text(s, x, y, px, w, *c);
        }
        self.canvas.set_clip_rect(None);
    }

    /// Thick line made of small squares (for icon strokes like clock hands).
    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, t: i32, c: Color) {
        self.set_color(c);
        let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        let rects: Vec<Rect> = (0..=steps)
            .map(|i| {
                let x = x0 + (x1 - x0) * i / steps;
                let y = y0 + (y1 - y0) * i / steps;
                Rect::new(x - t / 2, y - t / 2, t as u32, t as u32)
            })
            .collect();
        let _ = self.canvas.fill_rects(&rects);
    }

    // ---------- text ----------

    fn glyph(&mut self, w: Weight, ch: char, px: u32) -> &Glyph {
        let key = (w, ch, px);
        if !self.glyphs.contains_key(&key) {
            let (m, coverage) = font(w).rasterize(ch, px as f32);
            let tex = if m.width > 0 && m.height > 0 {
                // White pixels, alpha = coverage; tinted at draw time.
                let mut rgba = Vec::with_capacity(coverage.len() * 4);
                for a in coverage {
                    rgba.extend_from_slice(&[255, 255, 255, a]);
                }
                self.tc
                    .create_texture_static(PixelFormatEnum::RGBA32, m.width as u32, m.height as u32)
                    .ok()
                    .and_then(|mut t| {
                        t.update(None, &rgba, m.width * 4).ok()?;
                        t.set_blend_mode(BlendMode::Blend);
                        Some(t)
                    })
            } else {
                None
            };
            self.glyphs.insert(
                key,
                Glyph {
                    tex,
                    w: m.width as u32,
                    h: m.height as u32,
                    xmin: m.xmin,
                    ymin: m.ymin,
                    advance: m.advance_width,
                },
            );
        }
        &self.glyphs[&key]
    }

    /// Draw text with its top at `y` (line ascent below it).
    pub fn text(&mut self, s: &str, x: i32, y: i32, px: u32, w: Weight, c: Color) {
        let ascent = font(w)
            .horizontal_line_metrics(px as f32)
            .map(|m| m.ascent)
            .unwrap_or(px as f32 * 0.8);
        let baseline = y as f32 + ascent;
        let mut pen = x as f32;
        for ch in s.chars() {
            let (dst, advance) = {
                let g = self.glyph(w, ch, px);
                let dst = g.tex.as_ref().map(|_| {
                    Rect::new(
                        (pen + g.xmin as f32).round() as i32,
                        (baseline - g.h as f32 - g.ymin as f32).round() as i32,
                        g.w,
                        g.h,
                    )
                });
                (dst, g.advance)
            };
            if let Some(dst) = dst {
                let g = self.glyphs.get_mut(&(w, ch, px)).unwrap();
                if let Some(t) = g.tex.as_mut() {
                    t.set_color_mod(c.r, c.g, c.b);
                    t.set_alpha_mod(c.a);
                    let _ = self.canvas.copy(t, None, dst);
                }
            }
            pen += advance;
        }
    }

    pub fn text_center(&mut self, s: &str, cx: i32, y: i32, px: u32, w: Weight, c: Color) {
        self.text(s, cx - text_width(s, px, w) / 2, y, px, w, c);
    }

    pub fn text_right(&mut self, s: &str, right: i32, y: i32, px: u32, w: Weight, c: Color) {
        self.text(s, right - text_width(s, px, w), y, px, w, c);
    }

    // ---------- images ----------

    /// Draw a long-lived image (tile icons), centered on (cx, cy) at its own
    /// size. Uploaded once and kept for the life of the renderer.
    pub fn image(&mut self, img: &Art, cx: i32, cy: i32) {
        if !self.images.contains_key(&img.id) {
            let Ok(mut tex) = self
                .tc
                .create_texture_static(PixelFormatEnum::RGBA32, img.w, img.h)
            else {
                return;
            };
            if tex.update(None, &img.rgba, (img.w * 4) as usize).is_err() {
                return;
            }
            tex.set_blend_mode(BlendMode::Blend);
            self.images.insert(img.id, tex);
        }
        let dst = Rect::new(cx - img.w as i32 / 2, cy - img.h as i32 / 2, img.w, img.h);
        let _ = self.canvas.copy(&self.images[&img.id], None, dst);
    }

    /// Draw a cover. The texture is uploaded once per cover (by id) and reused.
    pub fn cover(&mut self, art: &Art, dst: Rect) {
        if self.cover.as_ref().map(|(id, _)| *id) != Some(art.id) {
            if let Some((_, old)) = self.cover.take() {
                // SAFETY: the texture belongs to this renderer, which is alive.
                unsafe { old.destroy() };
            }
            let Ok(mut tex) = self
                .tc
                .create_texture_static(PixelFormatEnum::RGBA32, art.w, art.h)
            else {
                return;
            };
            if tex.update(None, &art.rgba, (art.w * 4) as usize).is_err() {
                return;
            }
            self.cover = Some((art.id, tex));
        }
        if let Some((_, t)) = &self.cover {
            let _ = self.canvas.copy(t, None, dst);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_truncates() {
        let long = "Une chanson avec un titre beaucoup trop long";
        let f = fit(long, 200, 24, Weight::Regular);
        assert!(f.ends_with("..."));
        assert!(text_width(&f, 24, Weight::Regular) <= 200);
        assert_eq!(fit("Hi", 1000, 24, Weight::Regular), "Hi");
    }

    #[test]
    fn wrap_limits_lines() {
        let l = wrap(
            "un deux trois quatre cinq six sept huit neuf dix",
            120,
            24,
            Weight::Bold,
            2,
        );
        assert_eq!(l.len(), 2);
        assert!(l.iter().all(|s| text_width(s, 24, Weight::Bold) <= 120));
    }

    #[test]
    fn backdrop_blob_tints_centre_only() {
        let blob = Blob {
            x: 5.0,
            y: 5.0,
            radius: 4.0,
            color: Color::RGB(0, 0, 255),
            strength: 1.0,
        };
        let px = paint_backdrop(
            10,
            10,
            Color::RGB(255, 255, 255),
            Color::RGB(255, 255, 255),
            &[blob],
        );
        let at = |x: usize, y: usize| &px[(y * 10 + x) * 4..(y * 10 + x) * 4 + 3];
        assert_eq!(at(5, 5), &[0, 0, 255]);
        assert_eq!(at(0, 0), &[255, 255, 255]);
    }

    #[test]
    fn corner_inset_shape() {
        assert_eq!(corner_inset(10, 20, 100), 0);
        assert!(corner_inset(10, 0, 100) > corner_inset(10, 5, 100));
        assert_eq!(corner_inset(10, 0, 100), corner_inset(10, 99, 100));
    }

    #[test]
    fn time_format() {
        assert_eq!(fmt_ms(65_000), "1:05");
    }

    #[test]
    fn french_accents_have_width() {
        assert!(text_width("é", 24, Weight::Regular) > 0);
    }
}
