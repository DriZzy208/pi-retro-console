//! Settings app: a scrolling list of rows. Up/Down moves, Left/Right changes a
//! value, Select toggles or runs an action (actions ask for a second press).
//! Every change is saved to settings.toml right away.

use crate::app::{App, Request, Screen};
use crate::config::Language;
use crate::i18n::t;
use crate::input::Action;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Header(&'static str),
    // Automation
    AutoOpen,
    AutoClose,
    HbShutdown,
    BootStart,
    // Screen
    Ambient,
    Black,
    Overscan,
    // Controllers
    WiimoteHold,
    WiimoteStatus,
    // Language / time
    Lang,
    ClockFmt,
    ClockStyle,
    // Mac / network (read-only)
    Bridge,
    Address,
    Token,
    // System
    Reboot,
    PowerOff,
    Quit,
    Version,
}

pub const ITEMS: &[Item] = &[
    Item::Header("sec_lang"),
    Item::Lang,
    Item::ClockFmt,
    Item::ClockStyle,
    Item::Header("sec_auto"),
    Item::AutoOpen,
    Item::AutoClose,
    Item::HbShutdown,
    Item::BootStart,
    Item::Header("sec_screen"),
    Item::Ambient,
    Item::Black,
    Item::Overscan,
    Item::Header("sec_input"),
    Item::WiimoteHold,
    Item::WiimoteStatus,
    Item::Header("sec_mac"),
    Item::Bridge,
    Item::Address,
    Item::Token,
    Item::Header("sec_system"),
    Item::Reboot,
    Item::PowerOff,
    Item::Quit,
    Item::Version,
];

const CLOSE_STEPS: &[u64] = &[0, 15, 30, 60, 120];
const HB_STEPS: &[u64] = &[0, 300, 600, 1800];
const AMBIENT_STEPS: &[u64] = &[60, 120, 300, 600, 0];
const BLACK_STEPS: &[u64] = &[300, 900, 1800, 3600, 0];
const CONFIRM_WINDOW: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Header,
    Toggle,
    Choice,
    Info,
    Action,
}

impl Item {
    pub fn kind(self) -> Kind {
        use Item::*;
        match self {
            Header(_) => Kind::Header,
            AutoOpen | BootStart | ClockFmt => Kind::Toggle,
            AutoClose | HbShutdown | Ambient | Black | Overscan | Lang | WiimoteHold | ClockStyle => Kind::Choice,
            Bridge | Address | Token | Version | WiimoteStatus => Kind::Info,
            Reboot | PowerOff | Quit => Kind::Action,
        }
    }

    pub fn label(self, lang: Language) -> &'static str {
        use Item::*;
        let key = match self {
            Header(k) => k,
            AutoOpen => "auto_open",
            AutoClose => "auto_close",
            HbShutdown => "hb_shutdown",
            BootStart => "boot_start",
            Ambient => "ambient",
            Black => "black",
            Overscan => "overscan",
            Lang => "language",
            WiimoteHold => "wiimote_hold",
            WiimoteStatus => "wiimote",
            ClockFmt => "clock_fmt",
            ClockStyle => "clock_style",
            Bridge => "bridge",
            Address => "address",
            Token => "token",
            Reboot => "reboot",
            PowerOff => "poweroff",
            Quit => "quit",
            Version => "version",
        };
        t(lang, key)
    }

    /// Actions that only make sense on the Pi.
    pub fn pi_only(self) -> bool {
        matches!(self, Item::Reboot | Item::PowerOff | Item::BootStart)
    }
}

fn step(steps: &[u64], cur: u64, dir: i32, wrap: bool) -> u64 {
    let idx = steps.iter().position(|v| *v == cur).unwrap_or(0) as i32;
    let n = steps.len() as i32;
    let next = if wrap { (idx + dir).rem_euclid(n) } else { (idx + dir).clamp(0, n - 1) };
    steps[next as usize]
}

fn duration_text(lang: Language, secs: u64, zero_key: &str) -> String {
    if secs == 0 {
        t(lang, zero_key).to_string()
    } else if secs < 60 {
        format!("{secs} s")
    } else {
        format!("{} min", secs / 60)
    }
}

pub fn ago_text(lang: Language, secs: u64) -> String {
    let d = if secs < 60 { format!("{secs} s") } else { format!("{} min", secs / 60) };
    format!("{} {d}{}", t(lang, "last_seen"), t(lang, "ago"))
}

impl App {
    pub fn settings_first_row() -> usize {
        ITEMS.iter().position(|i| i.kind() != Kind::Header).unwrap_or(0)
    }

    pub fn value_text(&self, item: Item, now: Instant) -> String {
        use Item::*;
        let lang = self.cfg.ui.language;
        let onoff = |b: bool| t(lang, if b { "on" } else { "off" }).to_string();
        match item {
            Header(_) => String::new(),
            AutoOpen => onoff(self.cfg.spotify.auto_open),
            AutoClose => duration_text(lang, self.cfg.spotify.close_after_pause_secs, "never"),
            HbShutdown => duration_text(lang, self.cfg.power.heartbeat_shutdown_secs().unwrap_or(0), "off"),
            BootStart => match self.boot_enabled {
                Some(b) => onoff(b),
                None => t(lang, "pi_only").to_string(),
            },
            Ambient => duration_text(lang, self.cfg.idle.ambient_after_secs, "never"),
            Black => duration_text(lang, self.cfg.idle.black_after_secs, "never"),
            Overscan => format!("{} %", self.cfg.display.safe_area_percent.round() as i32),
            Lang => match lang {
                Language::Fr => "Français".into(),
                Language::En => "English".into(),
            },
            WiimoteHold => t(lang, if self.cfg.input.wiimote_sideways { "sideways" } else { "upright" }).into(),
            WiimoteStatus => {
                if !cfg!(target_os = "linux") {
                    t(lang, "pi_only").into()
                } else if self.wiimotes > 0 {
                    t(lang, "connected_f").into()
                } else {
                    t(lang, "not_detected").into()
                }
            }
            ClockStyle => crate::i18n::clock_style_name(lang, self.cfg.ui.clock_style).into(),
            ClockFmt => if self.cfg.ui.clock_24h { "24 h".into() } else { "12 h".into() },
            Bridge => match self.last_heartbeat {
                None => t(lang, "never_seen").into(),
                Some(at) => {
                    let secs = now.saturating_duration_since(at).as_secs();
                    if secs < 45 { t(lang, "connected").into() } else { ago_text(lang, secs) }
                }
            },
            Address => {
                let port = self.cfg.ipc.bind.rsplit(':').next().unwrap_or("7878");
                match &self.local_ip {
                    Some(ip) => format!("{ip}:{port}"),
                    None => t(lang, "unknown").into(),
                }
            }
            Token => self.cfg.ipc.token.clone(),
            Reboot | PowerOff | Quit => match self.confirm {
                Some((i, _)) if i == item => t(lang, "confirm").into(),
                _ if item.pi_only() && !cfg!(target_os = "linux") => t(lang, "pi_only").into(),
                _ => String::new(),
            },
            Version => env!("CARGO_PKG_VERSION").into(),
        }
    }

    pub fn settings_action(&mut self, a: Action, now: Instant) -> Option<Request> {
        if self.confirm.is_some_and(|(_, at)| now.duration_since(at) > CONFIRM_WINDOW) {
            self.confirm = None;
        }
        match a {
            Action::Back => {
                self.confirm = None;
                self.screen = Screen::Home;
                None
            }
            Action::Up | Action::Down => {
                self.confirm = None;
                let dir: i32 = if a == Action::Up { -1 } else { 1 };
                let mut i = self.settings_sel as i32;
                loop {
                    i += dir;
                    if i < 0 || i >= ITEMS.len() as i32 {
                        break;
                    }
                    if ITEMS[i as usize].kind() != Kind::Header {
                        self.settings_sel = i as usize;
                        break;
                    }
                }
                None
            }
            Action::Left => self.change(-1, false, now),
            Action::Right => self.change(1, false, now),
            Action::Select => self.change(1, true, now),
        }
    }

    fn change(&mut self, dir: i32, select: bool, now: Instant) -> Option<Request> {
        use Item::*;
        let item = ITEMS[self.settings_sel];
        match item {
            Header(_) | Bridge | Address | Token | Version | WiimoteStatus => return None,
            WiimoteHold => self.cfg.input.wiimote_sideways = !self.cfg.input.wiimote_sideways,
            AutoOpen => self.cfg.spotify.auto_open = !self.cfg.spotify.auto_open,
            ClockFmt => self.cfg.ui.clock_24h = !self.cfg.ui.clock_24h,
            ClockStyle => {
                use crate::config::ClockStyle as S;
                let all = S::ALL;
                let i = all.iter().position(|s| *s == self.cfg.ui.clock_style).unwrap_or(0) as i32;
                let n = all.len() as i32;
                let next = if select { (i + 1).rem_euclid(n) } else { (i + dir).clamp(0, n - 1) };
                self.cfg.ui.clock_style = all[next as usize];
            }
            AutoClose => {
                let c = &mut self.cfg.spotify.close_after_pause_secs;
                *c = step(CLOSE_STEPS, *c, dir, select);
            }
            HbShutdown => {
                let cur = self.cfg.power.heartbeat_shutdown_secs().unwrap_or(0);
                let next = step(HB_STEPS, cur, dir, select);
                self.cfg.power.shutdown_after_heartbeat_loss_secs = Some(next);
                // Re-arm from now: turning it on must not power off immediately
                // because of a heartbeat that's already old.
                self.shutdown_requested = false;
                if self.last_heartbeat.is_some() {
                    self.last_heartbeat = Some(now);
                }
            }
            Ambient => {
                let c = &mut self.cfg.idle.ambient_after_secs;
                *c = step(AMBIENT_STEPS, *c, dir, select);
            }
            Black => {
                let c = &mut self.cfg.idle.black_after_secs;
                *c = step(BLACK_STEPS, *c, dir, select);
            }
            Overscan => {
                let d = if select { 1.0 } else { dir as f32 };
                let mut v = self.cfg.display.safe_area_percent.round() + d;
                if select && v > 12.0 {
                    v = 0.0;
                }
                self.cfg.display.safe_area_percent = v.clamp(0.0, 12.0);
            }
            Lang => {
                self.cfg.ui.language = match self.cfg.ui.language {
                    Language::Fr => Language::En,
                    Language::En => Language::Fr,
                }
            }
            BootStart => {
                let on = self.boot_enabled?;
                return Some(Request::SetBoot(!on));
            }
            Reboot | PowerOff | Quit => {
                if !select {
                    return None;
                }
                if item.pi_only() && !cfg!(target_os = "linux") {
                    return None;
                }
                return match self.confirm {
                    Some((i, _)) if i == item => {
                        self.confirm = None;
                        Some(match item {
                            Reboot => Request::Reboot,
                            PowerOff => Request::PowerOff,
                            _ => Request::Quit,
                        })
                    }
                    _ => {
                        self.confirm = Some((item, now));
                        None
                    }
                };
            }
        }
        if let Err(e) = self.cfg.save_settings() {
            eprintln!("[settings] {e}");
            let msg = format!("{}: {e}", t(self.cfg.ui.language, "saved_fail"));
            self.show_toast(msg, now);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_clamp_and_wrap() {
        assert_eq!(step(CLOSE_STEPS, 30, 1, false), 60);
        assert_eq!(step(CLOSE_STEPS, 120, 1, false), 120);
        assert_eq!(step(CLOSE_STEPS, 120, 1, true), 0);
        assert_eq!(step(CLOSE_STEPS, 0, -1, false), 0);
    }

    #[test]
    fn first_row_skips_header() {
        assert_eq!(ITEMS[App::settings_first_row()], Item::Lang);
    }
}
