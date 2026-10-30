//! Pi Retro Console launcher.
//!
//! Usage: pi-launcher [--config path/to/config.toml]
//!
//! On the Pi it runs fullscreen on KMS/DRM (SDL_VIDEODRIVER=kmsdrm, no X11).
//! On the Mac it opens a 640x480 window for development.

mod app;
mod art;
mod clockface;
mod config;
mod games;
mod i18n;
mod input;
mod ipc;
mod manifest;
mod render;
mod runner;
mod screens;
mod settings;
mod sys;
mod wiimote;

use app::{App, Request};
use config::{Config, DisplayConfig};
use input::InputMapper;
use ipc::Waker;
use app::Screen;
use render::Gfx;
use sdl2::controller::GameController;
use sdl2::event::Event;
use sdl2::keyboard::{Keycode, Mod};
use sdl2::{Sdl, VideoSubsystem};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{mpsc, Mutex};
use std::time::Instant;

/// Owns the window. Dropped while an external app runs so it can take the screen.
struct Display {
    gfx: Gfx,
    _video: VideoSubsystem,
}

impl Display {
    fn open(sdl: &Sdl, cfg: &DisplayConfig) -> Result<Self, String> {
        let video = sdl.video()?;
        let mut wb = video.window("Pi Retro Console", cfg.width, cfg.height);
        wb.position_centered();
        if cfg.fullscreen {
            wb.fullscreen_desktop();
        }
        let window = wb.build().map_err(|e| e.to_string())?;
        let mut canvas = window
            .into_canvas()
            // No .accelerated(): SDL picks the GPU renderer when there is one
            // and falls back to software otherwise.
            .present_vsync()
            .build()
            .map_err(|e| e.to_string())?;
        canvas.set_logical_size(cfg.width, cfg.height).map_err(|e| e.to_string())?;
        sdl.mouse().show_cursor(!cfg.fullscreen);
        Ok(Self { gfx: Gfx::new(canvas), _video: video })
    }
}

fn parse_args() -> Option<PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--config" | "-c" => return args.next().map(PathBuf::from),
            "--help" | "-h" => {
                println!("pi-launcher [--config path/to/config.toml]");
                std::process::exit(0);
            }
            other => eprintln!("ignoring unknown argument {other}"),
        }
    }
    None
}

fn main() {
    if let Err(e) = run() {
        eprintln!("fatal: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let cfg = Config::load(parse_args())?;
    let apps = manifest::load_all(&cfg.apps_dir);

    let sdl = sdl2::init()?;
    let mut display = Some(Display::open(&sdl, &cfg.display)?);
    let controllers_sys = sdl.game_controller()?;
    let events = sdl.event()?;
    let mut pump = sdl.event_pump()?;

    // LAN listener for now-playing + heartbeats.
    let wake_type = unsafe { events.register_event()? };
    let (ipc_tx, ipc_rx) = mpsc::channel();
    ipc::spawn(cfg.ipc.clone(), ipc_tx, events.event_sender(), Waker { type_id: wake_type });

    // Wii Remote (Linux): read directly, see wiimote.rs.
    let wm_state = wiimote::WiimoteState::default();
    wm_state.sideways.store(cfg.input.wiimote_sideways, Ordering::Relaxed);
    let (wm_tx, wm_rx) = mpsc::channel();
    let wm_sender = Mutex::new(events.event_sender());
    let wm_waker = Waker { type_id: wake_type };
    wiimote::spawn(wm_state.clone(), wm_tx, move || {
        if let Ok(s) = wm_sender.lock() {
            wm_waker.wake(&s);
        }
    });

    let mut controllers: Vec<GameController> = Vec::new();
    let mut input = InputMapper::default();
    let mut app = App::new(cfg, apps, Instant::now());
    app.boot_enabled = sys::boot_enabled(&app.cfg.power);
    app.local_ip = sys::local_ip();
    let mut prev_screen = app.screen;

    loop {
        // Sleep until input, a LAN message, or the next frame is due.
        // Nothing is drawn faster than the screen needs (power saving).
        let budget = app.frame_budget().as_millis() as u32;
        let mut batch: Vec<Event> = pump.wait_event_timeout(budget).into_iter().collect();
        batch.extend(pump.poll_iter());

        let mut request = None;
        for ev in batch {
            let now = Instant::now();
            match &ev {
                Event::Quit { .. } => return Ok(()),
                Event::KeyDown { keycode: Some(k), keymod, .. }
                    if *k == Keycode::Q && keymod.intersects(Mod::LCTRLMOD | Mod::LGUIMOD) =>
                {
                    return Ok(());
                }
                Event::ControllerDeviceAdded { which, .. } => match controllers_sys.open(*which) {
                    Ok(c) => {
                        eprintln!("[input] controller: {}", c.name());
                        controllers.push(c);
                    }
                    Err(e) => eprintln!("[input] cannot open controller: {e}"),
                },
                Event::ControllerDeviceRemoved { which, .. } => {
                    controllers.retain(|c| c.instance_id() != *which);
                }
                _ => {
                    if let Some(action) = input.map(&ev) {
                        request = request.or(app.on_action(action, now));
                    }
                }
            }
        }

        for action in wm_rx.try_iter() {
            request = request.or(app.on_action(action, Instant::now()));
        }

        let now = Instant::now();
        while let Ok(msg) = ipc_rx.try_recv() {
            app.on_ipc(msg, now);
        }
        request = request.or(app.tick(now));

        match request {
            Some(req @ (Request::LaunchCommand(_) | Request::LaunchGame(..) | Request::RetroArchMenu)) => {
                let lang = app.cfg.ui.language;
                // Build the command first, so a missing core never blanks the screen.
                let job: Result<Box<dyn FnOnce() -> Result<(), String>>, String> = match req {
                    Request::LaunchCommand(idx) => {
                        let entry = app.apps[idx].clone();
                        Ok(Box::new(move || runner::run_blocking(&entry)))
                    }
                    Request::LaunchGame(s, i) => {
                        let sg = &app.library[s];
                        match games::command(&app.cfg.games, &app.cfg.dir, sg.sys, &sg.games[i]) {
                            Ok(cmd) => Ok(Box::new(move || runner::run_cmd(&cmd))),
                            Err(core) => Err(format!("{}: {core}", i18n::t(lang, "core_missing"))),
                        }
                    }
                    _ => {
                        let cmd = games::menu_command(&app.cfg.games, &app.cfg.dir);
                        Ok(Box::new(move || runner::run_cmd(&cmd)))
                    }
                };
                let job = match job {
                    Ok(j) => j,
                    Err(e) => {
                        app.show_toast(e, Instant::now());
                        continue;
                    }
                };
                drop(display.take()); // release KMS/DRM for the child
                let result = job();
                display = Some(Display::open(&sdl, &app.cfg.display)?);
                for _ in pump.poll_iter() {} // drop input that happened in-game
                for _ in wm_rx.try_iter() {}
                input.reset();
                let now = Instant::now();
                app.resume(now);
                if let Err(e) = result {
                    app.show_toast(e, now);
                }
            }
            Some(Request::Shutdown) => {
                eprintln!("[power] heartbeat lost, shutting down");
                if let Err(e) = sys::run(&app.cfg.power.shutdown_command) {
                    app.show_toast(e, Instant::now());
                }
            }
            Some(Request::PowerOff) => {
                if let Err(e) = sys::run(&app.cfg.power.shutdown_command) {
                    app.show_toast(e, Instant::now());
                }
            }
            Some(Request::Reboot) => {
                if let Err(e) = sys::run(&app.cfg.power.reboot_command) {
                    app.show_toast(e, Instant::now());
                }
            }
            Some(Request::Quit) => return Ok(()),
            Some(Request::SetBoot(on)) => {
                if let Err(e) = sys::set_boot(&app.cfg.power, on) {
                    app.show_toast(e, Instant::now());
                }
                app.boot_enabled = sys::boot_enabled(&app.cfg.power);
            }
            None => {}
        }

        // Entering Settings: refresh values that can change outside the launcher.
        if app.screen == Screen::Settings && prev_screen != Screen::Settings {
            app.boot_enabled = sys::boot_enabled(&app.cfg.power);
            app.local_ip = sys::local_ip();
        }
        prev_screen = app.screen;
        wm_state.sideways.store(app.cfg.input.wiimote_sideways, Ordering::Relaxed);
        app.wiimotes = wm_state.connected.load(Ordering::Relaxed);
        app.controllers = controllers.len() + app.wiimotes;

        if let Some(d) = display.as_mut() {
            screens::draw(&mut d.gfx, &app, Instant::now());
        }
    }
}
