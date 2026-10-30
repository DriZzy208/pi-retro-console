//! Album art: decoded off the main thread (in the IPC thread) into a small
//! RGBA buffer, then uploaded as a texture when drawn.

use base64::Engine;
use image::imageops::FilterType;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Size of the cover on screen, in logical pixels (square).
pub const ART_SIZE: u32 = 272;

pub struct Art {
    /// Unique per decoded image, so the renderer uploads each cover only once.
    pub id: u64,
    pub w: u32,
    pub h: u32,
    /// Tightly packed RGBA, `w * h * 4` bytes.
    pub rgba: Vec<u8>,
    /// Average color, used to tint the now-playing background.
    pub avg: (u8, u8, u8),
}

impl std::fmt::Debug for Art {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Art({}x{})", self.w, self.h)
    }
}

/// base64 JPEG/PNG -> `size` x `size` RGBA.
pub fn decode_b64(b64: &str, size: u32) -> Result<Art, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64.trim())
        .map_err(|e| format!("base64: {e}"))?;
    let img = image::load_from_memory(&bytes).map_err(|e| format!("image: {e}"))?;
    // Triangle is a good quality/speed trade-off on a Pi for a one-off resize.
    Ok(from_rgba(img.resize_to_fill(size, size, FilterType::Triangle).to_rgba8()))
}

/// Image file (PNG/JPEG) scaled to fit inside `max` x `max`, keeping its
/// aspect ratio and transparency. Used for custom tile icons.
pub fn load_icon(path: &std::path::Path, max: u32) -> Result<Art, String> {
    let img = image::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(from_rgba(img.resize(max, max, FilterType::Triangle).to_rgba8()))
}

fn from_rgba(small: image::RgbaImage) -> Art {
    let (w, h) = (small.width(), small.height());
    let rgba = small.into_raw();
    let avg = average(&rgba);
    Art { id: NEXT_ID.fetch_add(1, Ordering::Relaxed), w, h, rgba, avg }
}

fn average(rgba: &[u8]) -> (u8, u8, u8) {
    let n = (rgba.len() / 4).max(1) as u64;
    let (mut r, mut g, mut b) = (0u64, 0u64, 0u64);
    for px in rgba.chunks_exact(4) {
        r += px[0] as u64;
        g += px[1] as u64;
        b += px[2] as u64;
    }
    ((r / n) as u8, (g / n) as u8, (b / n) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn decodes_and_resizes_png() {
        let src = image::RgbaImage::from_pixel(64, 32, image::Rgba([200, 10, 10, 255]));
        let mut buf = Cursor::new(Vec::new());
        src.write_to(&mut buf, image::ImageFormat::Png).unwrap();
        let b64 = base64::engine::general_purpose::STANDARD.encode(buf.get_ref());
        let art = decode_b64(&b64, 16).unwrap();
        assert_eq!((art.w, art.h), (16, 16));
        assert_eq!(art.rgba.len(), 16 * 16 * 4);
        assert_eq!(&art.rgba[..4], &[200, 10, 10, 255]);
        assert_eq!(art.avg, (200, 10, 10));
    }

    #[test]
    fn rejects_garbage() {
        assert!(decode_b64("not base64!!", 16).is_err());
        assert!(decode_b64("aGVsbG8=", 16).is_err());
    }
}
