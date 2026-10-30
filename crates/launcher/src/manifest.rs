//! Plug-in apps. Each app is a folder in `apps/` with a `manifest.toml`.
//! Adding an app means adding a folder: no launcher code changes.
//!
//! ```toml
//! name  = "Spotify"
//! icon  = "S"          # glyph drawn big on the tile
//! color = "#1DB954"
//! order = 20           # lower comes first
//!
//! [launch]
//! kind   = "builtin"   # a screen drawn by the launcher
//! screen = "now_playing"
//! ```
//!
//! or an external program (the launcher hands over the display while it runs):
//!
//! ```toml
//! [launch]
//! kind    = "command"
//! program = "retroarch"
//! args    = ["--appendconfig", "{app_dir}/retroarch-overrides.cfg"]
//! ```

use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    pub name: String,
    /// French name (falls back to `name`).
    #[serde(default)]
    pub name_fr: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    /// Optional image file in the app folder (PNG/JPEG, transparency OK),
    /// drawn on the tile instead of the built-in icon.
    #[serde(default)]
    pub icon_image: Option<String>,
    #[serde(default = "default_order")]
    pub order: i32,
    pub launch: Launch,
}

fn default_order() -> i32 {
    100
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Launch {
    Builtin {
        screen: BuiltinScreen,
    },
    Command {
        program: String,
        /// Used instead of `program` when running on macOS (development).
        #[serde(default)]
        program_macos: Option<String>,
        #[serde(default)]
        args: Vec<String>,
        #[serde(default)]
        env: BTreeMap<String, String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuiltinScreen {
    NowPlaying,
    Clock,
    Settings,
    Games,
}

#[derive(Debug, Clone)]
pub struct AppEntry {
    pub manifest: Manifest,
    pub dir: PathBuf,
    pub rgb: (u8, u8, u8),
    pub icon: Option<std::sync::Arc<crate::art::Art>>,
}

/// Max size of a custom tile icon, in logical pixels.
pub const ICON_MAX: u32 = 88;

impl AppEntry {
    pub fn display_name(&self, lang: crate::config::Language) -> &str {
        match (lang, &self.manifest.name_fr) {
            (crate::config::Language::Fr, Some(n)) => n,
            _ => &self.manifest.name,
        }
    }

    pub fn icon_char(&self) -> char {
        self.manifest
            .icon
            .as_deref()
            .and_then(|s| s.chars().next())
            .or_else(|| self.manifest.name.chars().next())
            .unwrap_or('?')
    }

    /// Replace `{app_dir}` in an argument with the app's folder.
    pub fn expand(&self, s: &str) -> String {
        s.replace("{app_dir}", &self.dir.to_string_lossy())
    }
}

pub fn load_all(dir: &Path) -> Vec<AppEntry> {
    let mut out = Vec::new();
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("[apps] cannot read {}: {e}", dir.display());
            return out;
        }
    };

    for entry in entries.flatten() {
        let app_dir = entry.path();
        let manifest_path = app_dir.join("manifest.toml");
        if !manifest_path.is_file() {
            continue;
        }
        let parsed = std::fs::read_to_string(&manifest_path)
            .map_err(|e| e.to_string())
            .and_then(|t| toml::from_str::<Manifest>(&t).map_err(|e| e.to_string()));
        match parsed {
            Ok(manifest) => {
                let rgb = manifest
                    .color
                    .as_deref()
                    .and_then(parse_hex)
                    .unwrap_or((70, 90, 160));
                let icon = manifest.icon_image.as_deref().and_then(|f| {
                    match crate::art::load_icon(&app_dir.join(f), ICON_MAX) {
                        Ok(a) => Some(std::sync::Arc::new(a)),
                        Err(e) => {
                            eprintln!("[apps] icon: {e} (using the built-in icon)");
                            None
                        }
                    }
                });
                out.push(AppEntry { manifest, dir: app_dir, rgb, icon });
            }
            Err(e) => eprintln!("[apps] skipping {}: {e}", manifest_path.display()),
        }
    }

    out.sort_by(|a, b| {
        (a.manifest.order, &a.manifest.name).cmp(&(b.manifest.order, &b.manifest.name))
    });
    eprintln!("[apps] loaded {} app(s) from {}", out.len(), dir.display());
    out
}

pub fn parse_hex(s: &str) -> Option<(u8, u8, u8)> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some(((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_command_manifest() {
        let m: Manifest = toml::from_str(
            r#"
            name = "Games"
            [launch]
            kind = "command"
            program = "retroarch"
            args = ["--appendconfig", "{app_dir}/x.cfg"]
            "#,
        )
        .unwrap();
        assert!(matches!(m.launch, Launch::Command { .. }));
        assert_eq!(m.order, 100);
    }

    #[test]
    fn parses_builtin_manifest() {
        let m: Manifest = toml::from_str(
            "name = \"Spotify\"\n[launch]\nkind = \"builtin\"\nscreen = \"now_playing\"\n",
        )
        .unwrap();
        assert!(matches!(m.launch, Launch::Builtin { screen: BuiltinScreen::NowPlaying }));
    }

    #[test]
    fn hex() {
        assert_eq!(parse_hex("#1DB954"), Some((0x1d, 0xb9, 0x54)));
        assert_eq!(parse_hex("nope"), None);
    }
}
