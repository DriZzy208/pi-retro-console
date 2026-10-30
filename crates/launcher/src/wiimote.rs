//! Wii Remote support (Linux, `hid-wiimote` kernel driver, Bluetooth).
//!
//! The kernel exposes the remote's core buttons as an evdev device named
//! exactly "Nintendo Wii Remote". Its D-pad uses KEY_UP/DOWN/LEFT/RIGHT, which
//! SDL doesn't always treat as a gamepad, so we read that device directly and
//! turn presses into launcher actions. No grab: RetroArch can still use the
//! remote while a game runs (we drop what queued up meanwhile).
//!
//! Held sideways (NES style, D-pad on the left), the D-pad is rotated:
//! the remote's "up" points left on screen.

use crate::input::Action;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const DEVICE_NAME: &str = "Nintendo Wii Remote";

const EV_KEY: u16 = 0x01;
const KEY_UP: u16 = 103;
const KEY_LEFT: u16 = 105;
const KEY_RIGHT: u16 = 106;
const KEY_DOWN: u16 = 108;
const KEY_NEXT: u16 = 407; // +
const KEY_PREVIOUS: u16 = 412; // -
const BTN_1: u16 = 0x101;
const BTN_2: u16 = 0x102;
const BTN_A: u16 = 0x130;
const BTN_B: u16 = 0x131;
const BTN_MODE: u16 = 0x13c; // Home

/// struct input_event: timeval (2 x long) + u16 type + u16 code + i32 value.
#[cfg(target_pointer_width = "64")]
const TIMEVAL: usize = 16;
#[cfg(not(target_pointer_width = "64"))]
const TIMEVAL: usize = 8;
const EVENT_SIZE: usize = TIMEVAL + 8;

/// Shared with the main loop.
#[derive(Clone, Default)]
pub struct WiimoteState {
    pub sideways: Arc<AtomicBool>,
    pub connected: Arc<AtomicUsize>,
}

pub fn map_key(code: u16, sideways: bool) -> Option<Action> {
    use Action::*;
    Some(match code {
        KEY_UP => if sideways { Left } else { Up },
        KEY_DOWN => if sideways { Right } else { Down },
        KEY_LEFT => if sideways { Down } else { Left },
        KEY_RIGHT => if sideways { Up } else { Right },
        BTN_2 | BTN_A | KEY_NEXT => Select,
        BTN_1 | BTN_B | BTN_MODE | KEY_PREVIOUS => Back,
        _ => return None,
    })
}

/// Decodes one raw input_event into (type, code, value).
fn parse(buf: &[u8]) -> (u16, u16, i32) {
    let t = u16::from_ne_bytes([buf[TIMEVAL], buf[TIMEVAL + 1]]);
    let c = u16::from_ne_bytes([buf[TIMEVAL + 2], buf[TIMEVAL + 3]]);
    let v = i32::from_ne_bytes([buf[TIMEVAL + 4], buf[TIMEVAL + 5], buf[TIMEVAL + 6], buf[TIMEVAL + 7]]);
    (t, c, v)
}

/// Starts the scanner (Linux only; a no-op elsewhere). `wake` is called after
/// each action so the main loop doesn't wait for its next frame.
pub fn spawn(state: WiimoteState, tx: Sender<Action>, wake: impl Fn() + Send + Sync + 'static) {
    if !cfg!(target_os = "linux") {
        return;
    }
    let wake = Arc::new(wake);
    let open: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
    thread::spawn(move || loop {
        for dev in find_devices(Path::new("/sys/class/input")) {
            let mut list = open.lock().unwrap();
            if list.contains(&dev) {
                continue;
            }
            let Ok(file) = File::open(&dev) else { continue };
            eprintln!("[wiimote] connected: {}", dev.display());
            list.push(dev.clone());
            drop(list);
            state.connected.fetch_add(1, Ordering::Relaxed);
            let (state, tx, wake, open) = (state.clone(), tx.clone(), wake.clone(), open.clone());
            thread::spawn(move || {
                read_device(file, &state, &tx, &*wake);
                eprintln!("[wiimote] disconnected: {}", dev.display());
                state.connected.fetch_sub(1, Ordering::Relaxed);
                open.lock().unwrap().retain(|p| p != &dev);
            });
        }
        thread::sleep(Duration::from_secs(3));
    });
}

fn find_devices(sys: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(sys) else { return Vec::new() };
    entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            if !name.starts_with("event") {
                return None;
            }
            let dev_name = std::fs::read_to_string(e.path().join("device/name")).ok()?;
            (dev_name.trim() == DEVICE_NAME).then(|| PathBuf::from("/dev/input").join(name))
        })
        .collect()
}

fn read_device(mut f: File, state: &WiimoteState, tx: &Sender<Action>, wake: &dyn Fn()) {
    let mut buf = [0u8; EVENT_SIZE];
    while f.read_exact(&mut buf).is_ok() {
        let (ty, code, value) = parse(&buf);
        // 1 = press, 2 = auto-repeat (only for moving around).
        if ty != EV_KEY || value == 0 {
            continue;
        }
        let Some(action) = map_key(code, state.sideways.load(Ordering::Relaxed)) else { continue };
        if value == 2 && matches!(action, Action::Select | Action::Back) {
            continue;
        }
        if tx.send(action).is_err() {
            return;
        }
        wake();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sideways_rotates_dpad() {
        assert_eq!(map_key(KEY_UP, true), Some(Action::Left));
        assert_eq!(map_key(KEY_RIGHT, true), Some(Action::Up));
        assert_eq!(map_key(KEY_UP, false), Some(Action::Up));
        assert_eq!(map_key(BTN_2, true), Some(Action::Select));
        assert_eq!(map_key(BTN_1, true), Some(Action::Back));
        assert_eq!(map_key(999, true), None);
    }

    #[test]
    fn parses_input_event() {
        let mut buf = [0u8; EVENT_SIZE];
        buf[TIMEVAL..TIMEVAL + 2].copy_from_slice(&EV_KEY.to_ne_bytes());
        buf[TIMEVAL + 2..TIMEVAL + 4].copy_from_slice(&BTN_A.to_ne_bytes());
        buf[TIMEVAL + 4..TIMEVAL + 8].copy_from_slice(&1i32.to_ne_bytes());
        assert_eq!(parse(&buf), (EV_KEY, BTN_A, 1));
    }

    #[test]
    fn finds_device_by_name() {
        let root = std::env::temp_dir().join(format!("wm-sys-{}", std::process::id()));
        for (ev, name) in [("event3", "Nintendo Wii Remote"), ("event4", "Nintendo Wii Remote Accelerometer"), ("event5", "USB Keyboard")] {
            std::fs::create_dir_all(root.join(ev).join("device")).unwrap();
            std::fs::write(root.join(ev).join("device/name"), format!("{name}\n")).unwrap();
        }
        assert_eq!(find_devices(&root), vec![PathBuf::from("/dev/input/event3")]);
        std::fs::remove_dir_all(root).ok();
    }
}
