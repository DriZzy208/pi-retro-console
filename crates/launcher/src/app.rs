//! Launcher state machine: which screen is shown, idle ladder, now-playing
//! auto-open/close and the heartbeat-based power-off. No SDL drawing here,
//! so it stays testable.

use crate::art::Art;
use crate::config::Config;
use crate::input::Action;
use crate::ipc::IpcEvent;
use crate::manifest::{AppEntry, BuiltinScreen, Launch};
use protocol::{NowPlaying, PlayerState};
use std::time::{Duration, Instant};

pub const GRID_COLS: usize = 3;
pub const GRID_ROWS: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    NowPlaying,
    Clock,
    Settings,
    Games,
    GameList,
    Ambient,
    Black,
}

impl Screen {
    /// Screens Spotify may take over. A running game is never interrupted
    /// because the launcher is not even running its loop then.
    fn interruptible(self) -> bool {
        matches!(self, Screen::Home | Screen::Ambient | Screen::Black)
    }
}

/// Things the main loop must do outside of the state machine.
#[derive(Debug, PartialEq, Eq)]
pub enum Request {
    LaunchCommand(usize),
    /// Play a game: (index in library, index in that console's games).
    LaunchGame(usize, usize),
    RetroArchMenu,
    /// Heartbeat lost (automatic).
    Shutdown,
    /// From Settings (manual, confirmed).
    PowerOff,
    Reboot,
    Quit,
    /// Enable/disable start at boot (systemd).
    SetBoot(bool),
}

pub struct Track {
    pub info: NowPlaying,
    pub art: Option<Art>,
    anchor_pos_ms: u64,
    anchor_at: Instant,
}

impl Track {
    /// Current position. Interpolated between updates while playing; estimated
    /// from first sight when the source has no position (Last.fm).
    pub fn position_ms(&self, now: Instant) -> u64 {
        let pos = if self.info.state == PlayerState::Playing {
            self.anchor_pos_ms + now.duration_since(self.anchor_at).as_millis() as u64
        } else {
            self.anchor_pos_ms
        };
        if self.info.duration_ms > 0 {
            pos.min(self.info.duration_ms)
        } else {
            pos
        }
    }

    fn same_track(&self, other: &NowPlaying) -> bool {
        self.info.title == other.title && self.info.artist == other.artist
    }
}

pub struct App {
    pub cfg: Config,
    pub apps: Vec<AppEntry>,
    pub selected: usize,
    pub screen: Screen,
    pub track: Option<Track>,
    pub toast: Option<(String, Instant)>,
    pub started: Instant,
    pub last_heartbeat: Option<Instant>,
    // Settings app state.
    pub settings_sel: usize,
    pub confirm: Option<(crate::settings::Item, Instant)>,
    /// None = not on a Pi / unknown (the setting shows "Pi only").
    pub boot_enabled: Option<bool>,
    pub local_ip: Option<String>,
    /// Wii Remotes currently connected (Linux).
    pub wiimotes: usize,
    /// All connected controllers (SDL game controllers + Wii Remotes).
    pub controllers: usize,
    /// The Clock is standing in for Spotify (nothing playing); music
    /// starting switches back to the now-playing screen.
    pub clock_for_music: bool,
    /// Scanned when the Games screen opens.
    pub library: Vec<crate::games::SystemGames>,
    pub games_sys: usize,
    pub games_sel: usize,
    /// Carousel rotation: target (moves in steps) and view (eased toward it).
    /// Continuous floats so wrapping around the ring animates the short way.
    pub sys_target: f32,
    pub sys_view: f32,
    pub game_target: f32,
    pub game_view: f32,
    last_tick: Instant,
    pub(crate) shutdown_requested: bool,
    last_input: Instant,
    paused_since: Option<Instant>,
}

impl App {
    pub fn new(cfg: Config, apps: Vec<AppEntry>, now: Instant) -> Self {
        Self {
            cfg,
            apps,
            selected: 0,
            screen: Screen::Home,
            track: None,
            toast: None,
            started: now,
            last_input: now,
            paused_since: None,
            last_heartbeat: None,
            settings_sel: App::settings_first_row(),
            confirm: None,
            boot_enabled: None,
            local_ip: None,
            wiimotes: 0,
            controllers: 0,
            clock_for_music: false,
            library: Vec::new(),
            games_sys: 0,
            games_sel: 0,
            sys_target: 0.0,
            sys_view: 0.0,
            game_target: 0.0,
            game_view: 0.0,
            last_tick: now,
            shutdown_requested: false,
        }
    }

    pub fn first_visible_row(&self) -> usize {
        let row = self.selected / GRID_COLS;
        row.saturating_sub(GRID_ROWS - 1)
    }

    pub fn show_toast(&mut self, msg: impl Into<String>, now: Instant) {
        self.toast = Some((msg.into(), now + Duration::from_secs(4)));
    }

    /// Call after returning from an external app (stays on the same screen,
    /// e.g. the game list you launched from).
    pub fn resume(&mut self, now: Instant) {
        self.last_input = now;
    }

    pub fn on_action(&mut self, a: Action, now: Instant) -> Option<Request> {
        self.last_input = now;
        match self.screen {
            // Any button wakes the screen; the press is consumed.
            Screen::Ambient | Screen::Black => {
                self.screen = Screen::Home;
                None
            }
            Screen::NowPlaying | Screen::Clock => {
                if a == Action::Back {
                    self.screen = Screen::Home;
                    self.clock_for_music = false;
                }
                None
            }
            Screen::Settings => self.settings_action(a, now),
            Screen::Games => self.games_action(a),
            Screen::GameList => self.game_list_action(a),
            Screen::Home => self.home_action(a),
        }
    }

    fn home_action(&mut self, a: Action) -> Option<Request> {
        if self.apps.is_empty() {
            return None;
        }
        if a == Action::Select {
            return self.open(self.selected);
        }
        self.selected = grid_nav(self.selected, self.apps.len(), a);
        None
    }

    /// Tiles on the Games screen: one per console + the RetroArch menu.
    pub fn games_tiles(&self) -> usize {
        self.library.len() + 1
    }

    fn games_action(&mut self, a: Action) -> Option<Request> {
        let n = self.games_tiles();
        match a {
            Action::Back => self.screen = Screen::Home,
            Action::Select if self.games_sys >= self.library.len() => {
                return Some(Request::RetroArchMenu)
            }
            Action::Select | Action::Down => {
                self.games_sel = 0;
                self.game_target = 0.0;
                self.game_view = 0.0;
                self.screen = Screen::GameList;
            }
            Action::Left => self.games_sys = ring_step(&mut self.sys_target, -1.0, n),
            Action::Right => self.games_sys = ring_step(&mut self.sys_target, 1.0, n),
            Action::Up => {}
        }
        None
    }

    fn game_list_action(&mut self, a: Action) -> Option<Request> {
        let n = self
            .library
            .get(self.games_sys)
            .map_or(0, |s| s.games.len());
        match a {
            Action::Back => self.screen = Screen::Games,
            Action::Left => self.games_sel = ring_step(&mut self.game_target, -1.0, n),
            Action::Right => self.games_sel = ring_step(&mut self.game_target, 1.0, n),
            // Up/Down turn the ring 5 games at a time.
            Action::Up => self.games_sel = ring_step(&mut self.game_target, -5.0, n),
            Action::Down => self.games_sel = ring_step(&mut self.game_target, 5.0, n),
            Action::Select if n > 0 => {
                return Some(Request::LaunchGame(self.games_sys, self.games_sel))
            }
            Action::Select => {}
        }
        None
    }

    /// Carousels still turning (the loop then draws at 60 fps).
    pub fn animating(&self) -> bool {
        (self.sys_target - self.sys_view).abs() > 0.001
            || (self.game_target - self.game_view).abs() > 0.001
    }

    fn open_games(&mut self) {
        let prev = self.library.get(self.games_sys).map(|s| s.sys.id);
        self.library = crate::games::scan(&self.cfg.games, &self.cfg.dir);
        // Keep the same console selected if it still exists.
        self.games_sys = prev
            .and_then(|id| self.library.iter().position(|s| s.sys.id == id))
            .unwrap_or(0);
        self.sys_target = self.games_sys as f32;
        self.sys_view = self.sys_target;
    }

    fn open(&mut self, idx: usize) -> Option<Request> {
        match &self.apps[idx].manifest.launch {
            Launch::Builtin { screen } => {
                self.clock_for_music = false;
                self.screen = match screen {
                    BuiltinScreen::NowPlaying => Screen::NowPlaying,
                    BuiltinScreen::Clock => Screen::Clock,
                    BuiltinScreen::Settings => Screen::Settings,
                    BuiltinScreen::Games => Screen::Games,
                };
                if self.screen == Screen::Games {
                    self.open_games();
                }
                // Opened by hand: show it even with nothing playing.
                None
            }
            Launch::Command { .. } => Some(Request::LaunchCommand(idx)),
        }
    }

    pub fn on_ipc(&mut self, ev: IpcEvent, now: Instant) {
        match ev {
            IpcEvent::Heartbeat => self.last_heartbeat = Some(now),
            IpcEvent::NowPlaying(np, art) => {
                // Any message from the Mac also proves it's awake.
                if np.source == "mac" {
                    self.last_heartbeat = Some(now);
                }
                self.update_track(np, art, now);
            }
        }
    }

    fn update_track(&mut self, np: NowPlaying, art: Option<Art>, now: Instant) {
        let was_playing = self
            .track
            .as_ref()
            .is_some_and(|t| t.info.state == PlayerState::Playing);
        let playing = np.state == PlayerState::Playing;

        let (anchor_pos_ms, anchor_at) = match (&self.track, np.position_ms) {
            (_, Some(p)) => (p, now),
            (Some(t), None) if t.same_track(&np) => (t.position_ms(now), now),
            _ => (0, now),
        };
        // New cover if one came; otherwise keep the old one for the same track.
        let art = art.or_else(|| match self.track.as_mut() {
            Some(t) if t.same_track(&np) => t.art.take(),
            _ => None,
        });
        self.track = Some(Track {
            info: np,
            art,
            anchor_pos_ms,
            anchor_at,
        });

        if playing {
            self.paused_since = None;
            if self.screen == Screen::Clock && self.clock_for_music {
                // Back from the stand-in clock.
                self.screen = Screen::NowPlaying;
                self.clock_for_music = false;
                self.select_tile(BuiltinScreen::NowPlaying);
            } else if !was_playing && self.cfg.spotify.auto_open && self.screen.interruptible() {
                self.screen = Screen::NowPlaying;
                self.select_tile(BuiltinScreen::NowPlaying);
            }
        } else if self.paused_since.is_none() {
            self.paused_since = Some(now);
        }
        self.music_or_clock();
    }

    /// Nothing loaded, or Spotify stopped.
    pub fn nothing_playing(&self) -> bool {
        self.track
            .as_ref()
            .is_none_or(|t| t.info.state == PlayerState::Stopped)
    }

    /// On the Spotify screen when playback stops: switch to the Clock app.
    fn music_or_clock(&mut self) {
        if self.screen == Screen::NowPlaying && self.nothing_playing() {
            self.screen = Screen::Clock;
            self.clock_for_music = true;
            self.select_tile(BuiltinScreen::Clock);
        }
    }

    /// Move the home selector to the tile of a screen the launcher switched
    /// to by itself, so going back home lands on what was showing.
    fn select_tile(&mut self, screen: BuiltinScreen) {
        if let Some(i) = self.apps.iter().position(
            |e| matches!(&e.manifest.launch, Launch::Builtin { screen: s } if *s == screen),
        ) {
            self.selected = i;
        }
    }

    /// Time-driven transitions. Returns a request if the loop must act.
    pub fn tick(&mut self, now: Instant) -> Option<Request> {
        // Ease the carousels toward their target (frame-rate independent).
        let dt = now
            .saturating_duration_since(self.last_tick)
            .as_secs_f32()
            .min(0.1);
        self.last_tick = now;
        let k = 1.0 - (-dt * 11.0).exp();
        for (view, target) in [
            (&mut self.sys_view, self.sys_target),
            (&mut self.game_view, self.game_target),
        ] {
            *view += (target - *view) * k;
            if (target - *view).abs() < 0.001 {
                *view = target;
            }
        }

        if self.toast.as_ref().is_some_and(|(_, until)| now >= *until) {
            self.toast = None;
        }

        // Idle ladder: Home -> Ambient -> Black.
        let idle = now.duration_since(self.last_input);
        // 0 = never.
        let after = |secs: u64| (secs > 0).then(|| Duration::from_secs(secs));
        let ambient = after(self.cfg.idle.ambient_after_secs);
        let black = after(self.cfg.idle.black_after_secs);
        match self.screen {
            // The Clock idles too (burn-in): it becomes the dark drifting clock.
            Screen::Home | Screen::Clock | Screen::Settings | Screen::Games | Screen::GameList
                if ambient.is_some_and(|d| idle >= d) =>
            {
                self.screen = Screen::Ambient;
                self.clock_for_music = false;
            }
            Screen::Ambient if black.is_some_and(|d| idle >= d) => self.screen = Screen::Black,
            _ => {}
        }

        // Close now-playing after a long pause.
        if self.screen == Screen::NowPlaying && self.cfg.spotify.close_after_pause_secs > 0 {
            let limit = Duration::from_secs(self.cfg.spotify.close_after_pause_secs);
            if self
                .paused_since
                .is_some_and(|t| now.duration_since(t) >= limit)
            {
                self.screen = Screen::Home;
                self.last_input = now;
            }
        }

        // Power off when the Mac went quiet (only once a heartbeat was seen).
        if let (Some(limit), Some(last)) = (
            self.cfg.power.heartbeat_shutdown_secs(),
            self.last_heartbeat,
        ) {
            if !self.shutdown_requested && now.duration_since(last) >= Duration::from_secs(limit) {
                self.shutdown_requested = true;
                return Some(Request::Shutdown);
            }
        }
        None
    }

    /// How long the loop may sleep before the next redraw.
    pub fn frame_budget(&self) -> Duration {
        match self.screen {
            Screen::Ambient => Duration::from_millis(100),
            // Animated clock backgrounds run at 30 fps, only while on screen.
            Screen::Clock if self.cfg.ui.clock_style.animated() => Duration::from_millis(33),
            Screen::NowPlaying | Screen::Clock => Duration::from_millis(250),
            Screen::Games | Screen::GameList if self.animating() => Duration::from_millis(16),
            Screen::Home | Screen::Settings | Screen::Games | Screen::GameList => {
                Duration::from_millis(1000)
            }
            Screen::Black => Duration::from_millis(2000),
        }
    }
}

/// Turns a carousel by `d` items; returns the new selected index (wrapping).
pub fn ring_step(target: &mut f32, d: f32, n: usize) -> usize {
    if n == 0 {
        return 0;
    }
    *target += d;
    (target.round() as i64).rem_euclid(n as i64) as usize
}

/// Moves a selection in a GRID_COLS-wide grid of `n` tiles.
pub fn grid_nav(s: usize, n: usize, a: Action) -> usize {
    if n == 0 {
        return 0;
    }
    match a {
        Action::Left if !s.is_multiple_of(GRID_COLS) => s - 1,
        Action::Right if s % GRID_COLS < GRID_COLS - 1 && s + 1 < n => s + 1,
        Action::Up if s >= GRID_COLS => s - GRID_COLS,
        Action::Down if s + GRID_COLS < n => s + GRID_COLS,
        // Partial last row: jump to its last tile.
        Action::Down if s / GRID_COLS < (n - 1) / GRID_COLS => n - 1,
        _ => s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::Manifest;
    use std::path::PathBuf;

    fn entry(name: &str, launch: Launch) -> AppEntry {
        AppEntry {
            manifest: Manifest {
                name: name.into(),
                name_fr: None,
                icon: None,
                color: None,
                icon_image: None,
                order: 0,
                launch,
            },
            dir: PathBuf::from("."),
            rgb: (0, 0, 0),
            icon: None,
        }
    }

    fn app() -> (App, Instant) {
        let now = Instant::now();
        let apps = vec![
            entry(
                "Games",
                Launch::Command {
                    program: "true".into(),
                    program_macos: None,
                    args: vec![],
                    env: Default::default(),
                },
            ),
            entry(
                "Spotify",
                Launch::Builtin {
                    screen: BuiltinScreen::NowPlaying,
                },
            ),
            entry(
                "Clock",
                Launch::Builtin {
                    screen: BuiltinScreen::Clock,
                },
            ),
        ];
        (App::new(Config::default(), apps, now), now)
    }

    fn np(state: PlayerState) -> NowPlaying {
        NowPlaying {
            title: "T".into(),
            artist: "A".into(),
            album: String::new(),
            duration_ms: 100_000,
            position_ms: None,
            state,
            art_url: None,
            art_b64: None,
            is_ad: false,
            source: "mac".into(),
        }
    }

    #[test]
    fn grid_navigation() {
        let (mut a, now) = app();
        // 3 columns; add a 4th app so there's a partial second row.
        a.apps.push(a.apps[2].clone());
        a.on_action(Action::Right, now);
        a.on_action(Action::Right, now);
        assert_eq!(a.selected, 2);
        a.on_action(Action::Right, now); // end of row: stays
        assert_eq!(a.selected, 2);
        a.on_action(Action::Down, now); // nothing under it: jump to last tile
        assert_eq!(a.selected, 3);
        a.on_action(Action::Up, now);
        assert_eq!(a.selected, 0);
    }

    #[test]
    fn select_command_requests_launch() {
        let (mut a, now) = app();
        assert_eq!(
            a.on_action(Action::Select, now),
            Some(Request::LaunchCommand(0))
        );
    }

    #[test]
    fn idle_ladder() {
        let (mut a, now) = app();
        a.tick(now + Duration::from_secs(121));
        assert_eq!(a.screen, Screen::Ambient);
        a.tick(now + Duration::from_secs(901));
        assert_eq!(a.screen, Screen::Black);
        a.on_action(Action::Down, now + Duration::from_secs(902));
        assert_eq!(a.screen, Screen::Home);
    }

    #[test]
    fn music_auto_opens_and_closes_after_pause() {
        let (mut a, now) = app();
        a.on_ipc(IpcEvent::NowPlaying(np(PlayerState::Playing), None), now);
        assert_eq!(a.screen, Screen::NowPlaying);
        let t = now + Duration::from_secs(5);
        a.on_ipc(IpcEvent::NowPlaying(np(PlayerState::Paused), None), t);
        a.tick(t + Duration::from_secs(29));
        assert_eq!(a.screen, Screen::NowPlaying);
        a.tick(t + Duration::from_secs(31));
        assert_eq!(a.screen, Screen::Home);
    }

    #[test]
    fn estimated_position_freezes_on_pause() {
        let (mut a, now) = app();
        a.on_ipc(IpcEvent::NowPlaying(np(PlayerState::Playing), None), now);
        let t = now + Duration::from_secs(10);
        a.on_ipc(IpcEvent::NowPlaying(np(PlayerState::Paused), None), t);
        let pos = a
            .track
            .as_ref()
            .unwrap()
            .position_ms(t + Duration::from_secs(60));
        assert!((9_900..=10_100).contains(&pos), "{pos}");
    }

    fn cover() -> Option<Art> {
        Some(Art {
            id: 1,
            w: 1,
            h: 1,
            rgba: vec![1, 2, 3, 255],
            avg: (1, 2, 3),
        })
    }

    #[test]
    fn art_kept_for_same_track_dropped_for_new_one() {
        let (mut a, now) = app();
        a.on_ipc(IpcEvent::NowPlaying(np(PlayerState::Playing), cover()), now);
        // Seek/pause update for the same track: no art in the message, keep it.
        a.on_ipc(IpcEvent::NowPlaying(np(PlayerState::Paused), None), now);
        assert!(a.track.as_ref().unwrap().art.is_some());
        // Different track without art: placeholder.
        let mut other = np(PlayerState::Playing);
        other.title = "Other".into();
        a.on_ipc(IpcEvent::NowPlaying(other, None), now);
        assert!(a.track.as_ref().unwrap().art.is_none());
    }

    #[test]
    fn spotify_stops_shows_clock_then_switches_back() {
        let (mut a, now) = app();
        a.selected = 1; // Spotify
        a.on_action(Action::Select, now);
        // Opened by hand with nothing playing: stays on Spotify.
        assert_eq!(a.screen, Screen::NowPlaying);
        a.on_ipc(IpcEvent::NowPlaying(np(PlayerState::Playing), None), now);
        assert_eq!(a.screen, Screen::NowPlaying);
        a.on_ipc(IpcEvent::NowPlaying(np(PlayerState::Stopped), None), now);
        assert_eq!(a.screen, Screen::Clock);
        assert_eq!(a.selected, 2); // selector follows the screen: Clock tile
        a.on_ipc(IpcEvent::NowPlaying(np(PlayerState::Playing), None), now);
        assert_eq!(a.screen, Screen::NowPlaying);
        a.on_action(Action::Back, now);
        assert_eq!((a.screen, a.selected), (Screen::Home, 1));
    }

    #[test]
    fn clock_opened_by_hand_is_not_taken_over() {
        let (mut a, now) = app();
        a.selected = 2; // Clock
        a.on_action(Action::Select, now);
        a.on_ipc(IpcEvent::NowPlaying(np(PlayerState::Playing), None), now);
        assert_eq!(a.screen, Screen::Clock);
    }

    #[test]
    fn games_flow() {
        let (mut a, now) = app();
        let root = std::env::temp_dir().join(format!("pi-app-games-{}", std::process::id()));
        std::fs::create_dir_all(root.join("nes")).unwrap();
        std::fs::write(root.join("nes/B Game.nes"), b"x").unwrap();
        std::fs::write(root.join("nes/A Game.nes"), b"x").unwrap();
        a.cfg.games.roms_dir = root.to_string_lossy().into();
        a.apps.push(entry(
            "Jeux",
            Launch::Builtin {
                screen: BuiltinScreen::Games,
            },
        ));
        a.selected = 3;
        a.on_action(Action::Select, now);
        assert_eq!(a.screen, Screen::Games);
        assert_eq!(a.games_tiles(), 2); // NES + RetroArch menu
        a.on_action(Action::Select, now);
        assert_eq!(a.screen, Screen::GameList);
        a.on_action(Action::Right, now);
        assert_eq!(
            a.on_action(Action::Select, now),
            Some(Request::LaunchGame(0, 1))
        );
        a.on_action(Action::Right, now); // wraps around the ring
        assert_eq!(a.games_sel, 0);
        a.on_action(Action::Back, now);
        a.on_action(Action::Left, now); // ring wraps: RetroArch menu tile
        assert_eq!(
            a.on_action(Action::Select, now),
            Some(Request::RetroArchMenu)
        );
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn zero_disables_idle_and_auto_close() {
        let (mut a, now) = app();
        a.cfg.idle.ambient_after_secs = 0;
        a.cfg.spotify.close_after_pause_secs = 0;
        a.tick(now + Duration::from_secs(100_000));
        assert_eq!(a.screen, Screen::Home);
        a.on_ipc(IpcEvent::NowPlaying(np(PlayerState::Playing), None), now);
        a.on_ipc(IpcEvent::NowPlaying(np(PlayerState::Paused), None), now);
        a.tick(now + Duration::from_secs(100_000));
        assert_eq!(a.screen, Screen::NowPlaying);
    }

    #[test]
    fn settings_navigation_and_toggle() {
        let (mut a, now) = app();
        a.cfg.dir = std::env::temp_dir().join(format!("pi-app-test-{}", std::process::id()));
        std::fs::create_dir_all(&a.cfg.dir).unwrap();
        a.screen = Screen::Settings;
        a.settings_sel = crate::settings::ITEMS
            .iter()
            .position(|i| *i == crate::settings::Item::AutoOpen)
            .unwrap();
        assert!(a.cfg.spotify.auto_open);
        a.on_action(Action::Select, now); // AutoOpen
        assert!(!a.cfg.spotify.auto_open);
        a.on_action(Action::Up, now); // skips the section header
        assert_eq!(
            crate::settings::ITEMS[a.settings_sel],
            crate::settings::Item::ClockStyle
        );
        a.on_action(Action::Down, now);
        a.on_action(Action::Down, now);
        a.on_action(Action::Right, now); // AutoClose 30 -> 60
        assert_eq!(a.cfg.spotify.close_after_pause_secs, 60);
        a.on_action(Action::Back, now);
        assert_eq!(a.screen, Screen::Home);
        std::fs::remove_dir_all(&a.cfg.dir).ok();
    }

    #[test]
    fn quit_needs_confirmation() {
        let (mut a, now) = app();
        a.screen = Screen::Settings;
        a.settings_sel = crate::settings::ITEMS
            .iter()
            .position(|i| *i == crate::settings::Item::Quit)
            .unwrap();
        assert_eq!(a.on_action(Action::Select, now), None);
        assert_eq!(a.on_action(Action::Select, now), Some(Request::Quit));
    }

    #[test]
    fn shutdown_after_heartbeat_loss() {
        let (mut a, now) = app();
        a.cfg.power.shutdown_after_heartbeat_loss_secs = Some(300);
        assert_eq!(a.tick(now + Duration::from_secs(1000)), None); // never armed
        a.on_ipc(IpcEvent::Heartbeat, now);
        assert_eq!(
            a.tick(now + Duration::from_secs(301)),
            Some(Request::Shutdown)
        );
        assert_eq!(a.tick(now + Duration::from_secs(302)), None); // only once
    }
}
