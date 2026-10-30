//! Game library: which consoles exist, where their games are, and how to
//! start one in RetroArch with the right core.
//!
//! Layout on disk: `<roms_dir>/<system id>/<game files>`, e.g.
//! `/data/roms/snes/Super Game (USA).sfc`. Games live only on the Pi; they
//! are copied in through the "Jeux" network share (see pi/install.sh).

use crate::config::{GamesConfig, Language};
use std::path::{Path, PathBuf};

pub struct System {
    /// Folder name under roms_dir.
    pub id: &'static str,
    pub name_fr: &'static str,
    pub name_en: &'static str,
    /// Short label drawn on the tile badge.
    pub badge: &'static str,
    /// Accepted file extensions (lowercase).
    pub exts: &'static [&'static str],
    /// libretro core base name (file: `<core>_libretro.so` / `.dylib`).
    pub core: &'static str,
    pub rgb: (u8, u8, u8),
}

impl System {
    pub fn name(&self, lang: Language) -> &'static str {
        match lang {
            Language::Fr => self.name_fr,
            Language::En => self.name_en,
        }
    }
}

/// Cores chosen for a Pi 4 (accuracy vs speed), see the design doc.
pub const SYSTEMS: &[System] = &[
    System { id: "atari2600", name_fr: "Atari 2600", name_en: "Atari 2600", badge: "2600", exts: &["a26", "bin", "zip"], core: "stella2014", rgb: (196, 120, 60) },
    System { id: "nes", name_fr: "NES", name_en: "NES", badge: "NES", exts: &["nes", "fds", "unf", "zip"], core: "fceumm", rgb: (210, 60, 50) },
    System { id: "snes", name_fr: "Super Nintendo", name_en: "Super Nintendo", badge: "SNES", exts: &["sfc", "smc", "zip"], core: "snes9x", rgb: (120, 100, 200) },
    System { id: "gb", name_fr: "Game Boy", name_en: "Game Boy", badge: "GB", exts: &["gb", "zip"], core: "gambatte", rgb: (130, 150, 80) },
    System { id: "gbc", name_fr: "Game Boy Color", name_en: "Game Boy Color", badge: "GBC", exts: &["gbc", "zip"], core: "gambatte", rgb: (150, 80, 190) },
    System { id: "gba", name_fr: "Game Boy Advance", name_en: "Game Boy Advance", badge: "GBA", exts: &["gba", "zip"], core: "mgba", rgb: (90, 80, 200) },
    System { id: "mastersystem", name_fr: "Master System", name_en: "Master System", badge: "SMS", exts: &["sms", "zip"], core: "genesis_plus_gx", rgb: (200, 50, 60) },
    System { id: "genesis", name_fr: "Mega Drive", name_en: "Genesis", badge: "MD", exts: &["md", "gen", "smd", "bin", "zip"], core: "genesis_plus_gx", rgb: (40, 40, 50) },
    System { id: "n64", name_fr: "Nintendo 64", name_en: "Nintendo 64", badge: "N64", exts: &["n64", "z64", "v64", "zip"], core: "mupen64plus_next", rgb: (30, 140, 70) },
    System { id: "psx", name_fr: "PlayStation", name_en: "PlayStation", badge: "PS1", exts: &["chd", "cue", "pbp", "m3u"], core: "pcsx_rearmed", rgb: (110, 115, 125) },
    System { id: "dreamcast", name_fr: "Dreamcast", name_en: "Dreamcast", badge: "DC", exts: &["chd", "gdi", "cdi", "m3u"], core: "flycast", rgb: (230, 120, 40) },
];

#[derive(Debug, Clone)]
pub struct Game {
    pub name: String,
    pub path: PathBuf,
    /// File type shown on the row ("CHD", "SFC"...).
    pub ext: String,
}

pub struct SystemGames {
    pub sys: &'static System,
    pub games: Vec<Game>,
}

/// `~/x` -> `$HOME/x`.
pub fn expand_home(p: &str) -> PathBuf {
    match (p.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => PathBuf::from(home).join(rest),
        _ => PathBuf::from(p),
    }
}

/// "Super Game (USA) [!].sfc" -> "Super Game".
pub fn clean_name(file_stem: &str) -> String {
    let mut out = String::new();
    let mut depth = 0i32;
    for c in file_stem.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = (depth - 1).max(0),
            _ if depth == 0 => out.push(if c == '_' { ' ' } else { c }),
            _ => {}
        }
    }
    let cleaned = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if cleaned.is_empty() { file_stem.to_string() } else { cleaned }
}

fn scan_system(dir: &Path, sys: &'static System) -> Vec<Game> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter(|p| {
            // macOS litter on exFAT/FAT: "._Game.sfc", ".DS_Store".
            p.file_name().and_then(|n| n.to_str()).is_some_and(|n| !n.starts_with('.'))
        })
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| sys.exts.contains(&e.to_ascii_lowercase().as_str()))
        })
        .collect();

    // Multi-disc games: hide the discs an .m3u playlist already lists.
    let mut listed: Vec<String> = Vec::new();
    for m3u in files.iter().filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("m3u"))) {
        if let Ok(text) = std::fs::read_to_string(m3u) {
            listed.extend(text.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty() && !l.starts_with('#')));
        }
    }
    files.retain(|p| {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        !listed.iter().any(|l| l == name)
    });

    let mut games: Vec<Game> = files
        .into_iter()
        .map(|path| {
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("?");
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_uppercase();
            Game { name: clean_name(stem), path, ext }
        })
        .collect();
    games.sort_by_key(|g| g.name.to_lowercase());
    games
}

/// Consoles that have at least one game, in table order.
pub fn scan(cfg: &GamesConfig, base: &Path) -> Vec<SystemGames> {
    let root = resolve(&cfg.roms_dir, base);
    SYSTEMS
        .iter()
        .map(|sys| SystemGames { sys, games: scan_system(&root.join(sys.id), sys) })
        .filter(|s| !s.games.is_empty())
        .collect()
}

/// Relative paths in the config are relative to the config folder.
pub fn resolve(p: &str, base: &Path) -> PathBuf {
    let pb = expand_home(p);
    if pb.is_relative() { base.join(pb) } else { pb }
}

fn core_file(core: &str) -> String {
    let ext = if cfg!(target_os = "macos") { "dylib" } else { "so" };
    format!("{core}_libretro.{ext}")
}

/// Finds the core in the configured folders.
pub fn find_core(cfg: &GamesConfig, core: &str) -> Option<PathBuf> {
    let file = core_file(core);
    cfg.cores_dirs.iter().map(|d| expand_home(d).join(&file)).find(|p| p.is_file())
}

pub fn retroarch_program(cfg: &GamesConfig) -> String {
    if cfg!(target_os = "macos") { cfg.retroarch_macos.clone() } else { cfg.retroarch.clone() }
}

/// Full command line to play `game`, or a message saying what's missing.
pub fn command(cfg: &GamesConfig, base: &Path, sys: &System, game: &Game) -> Result<Vec<String>, String> {
    let core = find_core(cfg, sys.core).ok_or_else(|| core_file(sys.core))?;
    let mut cmd = vec![
        retroarch_program(cfg),
        "-L".into(),
        core.to_string_lossy().into(),
        game.path.to_string_lossy().into(),
    ];
    if !cfg.append_config.is_empty() {
        let extra = resolve(&cfg.append_config, base);
        if extra.is_file() {
            cmd.push("--appendconfig".into());
            cmd.push(extra.to_string_lossy().into());
        }
    }
    Ok(cmd)
}

/// RetroArch's own menu (core downloads, controller setup...).
pub fn menu_command(cfg: &GamesConfig, base: &Path) -> Vec<String> {
    let mut cmd = vec![retroarch_program(cfg)];
    if !cfg.append_config.is_empty() {
        let extra = resolve(&cfg.append_config, base);
        if extra.is_file() {
            cmd.push("--appendconfig".into());
            cmd.push(extra.to_string_lossy().into());
        }
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_names() {
        assert_eq!(clean_name("Super Game (USA) [!]"), "Super Game");
        assert_eq!(clean_name("Some_Title (Disc 1)"), "Some Title");
        assert_eq!(clean_name("(Beta)"), "(Beta)");
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pi-games-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn scans_filters_and_sorts() {
        let root = tmp("scan");
        let snes = root.join("snes");
        std::fs::create_dir_all(&snes).unwrap();
        for f in ["Zeta Quest (USA).sfc", "alpha Run.smc", "._alpha Run.smc", "notes.txt"] {
            std::fs::write(snes.join(f), b"x").unwrap();
        }
        let psx = root.join("psx");
        std::fs::create_dir_all(&psx).unwrap();
        for f in ["Big Game (Disc 1).chd", "Big Game (Disc 2).chd"] {
            std::fs::write(psx.join(f), b"x").unwrap();
        }
        std::fs::write(psx.join("Big Game.m3u"), "Big Game (Disc 1).chd\nBig Game (Disc 2).chd\n").unwrap();

        let cfg = GamesConfig { roms_dir: root.to_string_lossy().into(), ..GamesConfig::default() };
        let lib = scan(&cfg, Path::new("."));
        assert_eq!(lib.len(), 2);
        assert_eq!(lib[0].sys.id, "snes");
        let names: Vec<_> = lib[0].games.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["alpha Run", "Zeta Quest"]);
        assert_eq!(lib[1].games.len(), 1); // only the .m3u
        assert_eq!(lib[1].games[0].ext, "M3U");
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn missing_core_is_reported() {
        let cfg = GamesConfig { cores_dirs: vec!["/nonexistent".into()], ..GamesConfig::default() };
        let game = Game { name: "x".into(), path: "/x.sfc".into(), ext: "SFC".into() };
        let err = command(&cfg, Path::new("."), &SYSTEMS[2], &game).unwrap_err();
        assert!(err.starts_with("snes9x_libretro."));
    }

    #[test]
    fn finds_core_and_builds_command() {
        let dir = tmp("cores");
        std::fs::write(dir.join(core_file("fceumm")), b"").unwrap();
        let cfg = GamesConfig {
            cores_dirs: vec![dir.to_string_lossy().into()],
            append_config: String::new(),
            ..GamesConfig::default()
        };
        let game = Game { name: "x".into(), path: "/r/x.nes".into(), ext: "NES".into() };
        let cmd = command(&cfg, Path::new("."), &SYSTEMS[1], &game).unwrap();
        assert_eq!(cmd[1], "-L");
        assert!(cmd[2].ends_with(&core_file("fceumm")));
        assert_eq!(cmd[3], "/r/x.nes");
        std::fs::remove_dir_all(dir).ok();
    }
}
