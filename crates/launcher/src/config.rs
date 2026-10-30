//! Launcher configuration.
//!
//! Two files, merged:
//! - `config.toml`: written by hand (lookup: `--config <path>`, `$PI_LAUNCHER_CONFIG`,
//!   `./config.toml`, else built-in defaults).
//! - `settings.toml`, next to it: written by the Settings app. Its values win.
//!   Keeping them apart means the Settings app never rewrites (and strips the
//!   comments of) the hand-written file.
//!
//! Relative paths are resolved against the folder that holds `config.toml`.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const SETTINGS_FILE: &str = "settings.toml";

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Config {
    pub apps_dir: PathBuf,
    pub display: DisplayConfig,
    pub ui: UiConfig,
    pub input: InputConfig,
    pub ipc: IpcConfig,
    pub idle: IdleConfig,
    pub spotify: SpotifyConfig,
    pub power: PowerConfig,
    pub games: GamesConfig,
    /// Folder of config.toml; settings.toml is saved here.
    #[serde(skip)]
    pub dir: PathBuf,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct DisplayConfig {
    /// Logical resolution. Everything is drawn at this size and scaled to the output.
    pub width: u32,
    pub height: u32,
    /// true on the Pi (KMS/DRM), false for a window while developing on the Mac.
    pub fullscreen: bool,
    /// Overscan margin kept empty on every edge, in percent of the screen size.
    pub safe_area_percent: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    Fr,
    En,
}

/// Background of the Clock app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClockStyle {
    Glass,
    Plasma,
    Waves,
    Retro,
    Spiro,
}

impl ClockStyle {
    pub const ALL: [ClockStyle; 5] =
        [ClockStyle::Glass, ClockStyle::Plasma, ClockStyle::Waves, ClockStyle::Retro, ClockStyle::Spiro];

    pub fn animated(self) -> bool {
        self != ClockStyle::Glass
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    pub language: Language,
    pub clock_24h: bool,
    pub clock_style: ClockStyle,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct InputConfig {
    /// Wii Remote held sideways (NES style). false = held upright.
    pub wiimote_sideways: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct IpcConfig {
    pub enabled: bool,
    pub bind: String,
    /// Shared secret. Messages with another token are dropped.
    pub token: String,
    /// If not empty, only these source IPs may connect (e.g. your Mac's LAN IP).
    pub allowed_ips: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct IdleConfig {
    /// Home -> drifting clock. 0 = never.
    pub ambient_after_secs: u64,
    /// Drifting clock -> black. 0 = never.
    pub black_after_secs: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct SpotifyConfig {
    /// Open the now-playing screen when music starts (only from home/ambient/black).
    pub auto_open: bool,
    /// Go back home after this long paused or stopped. 0 = never.
    pub close_after_pause_secs: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct GamesConfig {
    /// One sub-folder per console (nes, snes, psx...). Relative = next to config.toml.
    pub roms_dir: String,
    pub retroarch: String,
    pub retroarch_macos: String,
    /// Where `<core>_libretro.so|dylib` files are looked up, in order.
    pub cores_dirs: Vec<String>,
    /// Extra RetroArch config (hotkeys, folders). Empty = none.
    pub append_config: String,
}

impl Default for GamesConfig {
    fn default() -> Self {
        let cores_dirs = if cfg!(target_os = "macos") {
            vec!["~/Library/Application Support/RetroArch/cores".into()]
        } else {
            vec![
                "~/.config/retroarch/cores".into(),
                "/usr/lib/aarch64-linux-gnu/libretro".into(),
                "/usr/lib/libretro".into(),
            ]
        };
        Self {
            roms_dir: "roms".into(),
            retroarch: "retroarch".into(),
            retroarch_macos: "/Applications/RetroArch.app/Contents/MacOS/RetroArch".into(),
            cores_dirs,
            append_config: String::new(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct PowerConfig {
    /// Shut down when no heartbeat came from the Mac for this long.
    /// Unset or 0 = off. Only armed after the first heartbeat is received.
    pub shutdown_after_heartbeat_loss_secs: Option<u64>,
    pub shutdown_command: Vec<String>,
    pub reboot_command: Vec<String>,
    /// systemd unit used by the "start at boot" setting (Pi only).
    pub boot_service: String,
    /// Unit file linked by `systemctl enable` (installed by pi/install.sh).
    pub boot_service_file: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            apps_dir: PathBuf::from("apps"),
            display: DisplayConfig::default(),
            ui: UiConfig::default(),
            input: InputConfig::default(),
            ipc: IpcConfig::default(),
            idle: IdleConfig::default(),
            spotify: SpotifyConfig::default(),
            power: PowerConfig::default(),
            games: GamesConfig::default(),
            dir: PathBuf::from("."),
        }
    }
}

impl Default for DisplayConfig {
    fn default() -> Self {
        Self { width: 640, height: 480, fullscreen: false, safe_area_percent: 8.0 }
    }
}

impl Default for UiConfig {
    fn default() -> Self {
        Self { language: Language::Fr, clock_24h: true, clock_style: ClockStyle::Waves }
    }
}

impl Default for InputConfig {
    fn default() -> Self {
        Self { wiimote_sideways: true }
    }
}

impl Default for IpcConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            bind: "0.0.0.0:7878".into(),
            token: "change-me".into(),
            allowed_ips: Vec::new(),
        }
    }
}

impl Default for IdleConfig {
    fn default() -> Self {
        Self { ambient_after_secs: 120, black_after_secs: 900 }
    }
}

impl Default for SpotifyConfig {
    fn default() -> Self {
        Self { auto_open: true, close_after_pause_secs: 30 }
    }
}

impl Default for PowerConfig {
    fn default() -> Self {
        Self {
            shutdown_after_heartbeat_loss_secs: None,
            shutdown_command: vec!["sudo".into(), "systemctl".into(), "poweroff".into()],
            reboot_command: vec!["sudo".into(), "systemctl".into(), "reboot".into()],
            boot_service: "pi-launcher".into(),
            boot_service_file: "/opt/pi-console/pi-launcher.service".into(),
        }
    }
}

impl PowerConfig {
    pub fn heartbeat_shutdown_secs(&self) -> Option<u64> {
        self.shutdown_after_heartbeat_loss_secs.filter(|s| *s > 0)
    }
}

/// Deep-merge `over` into `base` (tables merge, everything else is replaced).
fn merge(base: &mut toml::Value, over: toml::Value) {
    match (base, over) {
        (toml::Value::Table(b), toml::Value::Table(o)) => {
            for (k, v) in o {
                match b.get_mut(&k) {
                    Some(existing) => merge(existing, v),
                    None => {
                        b.insert(k, v);
                    }
                }
            }
        }
        (b, o) => *b = o,
    }
}

fn read_toml(path: &Path) -> Result<toml::Value, String> {
    let text =
        std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    toml::from_str(&text).map_err(|e| format!("bad toml {}: {e}", path.display()))
}

impl Config {
    pub fn load(explicit: Option<PathBuf>) -> Result<Self, String> {
        let candidate = explicit
            .or_else(|| std::env::var_os("PI_LAUNCHER_CONFIG").map(PathBuf::from))
            .or_else(|| {
                let p = PathBuf::from("config.toml");
                p.exists().then_some(p)
            });

        let (mut value, dir) = match &candidate {
            Some(path) => {
                eprintln!("[config] loading {}", path.display());
                let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
                (read_toml(path)?, dir)
            }
            None => {
                eprintln!("[config] no config file found, using defaults");
                (toml::Value::Table(Default::default()), PathBuf::from("."))
            }
        };

        let settings = dir.join(SETTINGS_FILE);
        if settings.is_file() {
            match read_toml(&settings) {
                Ok(over) => {
                    eprintln!("[config] applying {}", settings.display());
                    merge(&mut value, over);
                }
                // A broken settings file must not prevent the console from starting.
                Err(e) => eprintln!("[config] ignoring settings: {e}"),
            }
        }

        let mut cfg: Config = value.try_into().map_err(|e| format!("bad config: {e}"))?;
        cfg.dir = if dir.as_os_str().is_empty() { PathBuf::from(".") } else { dir };
        if cfg.apps_dir.is_relative() {
            cfg.apps_dir = cfg.dir.join(&cfg.apps_dir);
        }
        Ok(cfg)
    }

    /// Writes the values the Settings app manages to settings.toml.
    pub fn save_settings(&self) -> Result<(), String> {
        #[derive(Serialize)]
        struct Out {
            ui: OutUi,
            input: OutInput,
            display: OutDisplay,
            idle: OutIdle,
            spotify: OutSpotify,
            power: OutPower,
        }
        #[derive(Serialize)]
        struct OutUi {
            language: Language,
            clock_24h: bool,
            clock_style: ClockStyle,
        }
        #[derive(Serialize)]
        struct OutInput {
            wiimote_sideways: bool,
        }
        #[derive(Serialize)]
        struct OutDisplay {
            safe_area_percent: f32,
        }
        #[derive(Serialize)]
        struct OutIdle {
            ambient_after_secs: u64,
            black_after_secs: u64,
        }
        #[derive(Serialize)]
        struct OutSpotify {
            auto_open: bool,
            close_after_pause_secs: u64,
        }
        #[derive(Serialize)]
        struct OutPower {
            shutdown_after_heartbeat_loss_secs: u64,
        }

        let out = Out {
            ui: OutUi {
                language: self.ui.language,
                clock_24h: self.ui.clock_24h,
                clock_style: self.ui.clock_style,
            },
            input: OutInput { wiimote_sideways: self.input.wiimote_sideways },
            display: OutDisplay { safe_area_percent: self.display.safe_area_percent },
            idle: OutIdle {
                ambient_after_secs: self.idle.ambient_after_secs,
                black_after_secs: self.idle.black_after_secs,
            },
            spotify: OutSpotify {
                auto_open: self.spotify.auto_open,
                close_after_pause_secs: self.spotify.close_after_pause_secs,
            },
            power: OutPower {
                shutdown_after_heartbeat_loss_secs: self
                    .power
                    .heartbeat_shutdown_secs()
                    .unwrap_or(0),
            },
        };
        let text = format!(
            "# Written by the Settings app. Overrides config.toml. Delete to reset.\n\n{}",
            toml::to_string_pretty(&out).map_err(|e| e.to_string())?
        );
        let path = self.dir.join(SETTINGS_FILE);
        // Write then rename, so a power cut never leaves a half-written file.
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_override_config_and_roundtrip() {
        let dir = std::env::temp_dir().join(format!("pi-cfg-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join("config.toml");
        std::fs::write(&cfg_path, "[idle]\nambient_after_secs = 60\n[ipc]\ntoken = \"t\"\n").unwrap();

        let mut cfg = Config::load(Some(cfg_path.clone())).unwrap();
        assert_eq!(cfg.idle.ambient_after_secs, 60);
        assert_eq!(cfg.ipc.token, "t");

        cfg.idle.ambient_after_secs = 300;
        cfg.ui.language = Language::En;
        cfg.power.shutdown_after_heartbeat_loss_secs = Some(600);
        cfg.save_settings().unwrap();

        let again = Config::load(Some(cfg_path)).unwrap();
        assert_eq!(again.idle.ambient_after_secs, 300);
        assert_eq!(again.ui.language, Language::En);
        assert_eq!(again.power.heartbeat_shutdown_secs(), Some(600));
        assert_eq!(again.ipc.token, "t"); // untouched hand-written value
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn zero_means_off() {
        let mut p = PowerConfig::default();
        p.shutdown_after_heartbeat_loss_secs = Some(0);
        assert_eq!(p.heartbeat_shutdown_secs(), None);
    }
}
