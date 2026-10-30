//! LAN listener for now-playing updates and heartbeats.
//!
//! Push-based: sources connect and send newline-delimited JSON
//! (`protocol::Envelope`) only when something changes, so the Pi never polls.
//! Each message wakes the SDL loop through a custom user event.

use crate::art::{self, Art};
use crate::config::IpcConfig;
use protocol::{Envelope, NowPlaying, Payload};
use sdl2::event::{Event, EventSender};
use std::io::{BufRead, BufReader};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::Sender;
use std::thread;

// Channel message, moved once: the size difference between variants doesn't matter.
#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
pub enum IpcEvent {
    /// Track info, plus the decoded cover when this message carried one.
    NowPlaying(NowPlaying, Option<Art>),
    Heartbeat,
}

/// Wakes the main loop. `EventSender` is thread-safe; the type id comes
/// from `EventSubsystem::register_event`.
#[derive(Clone, Copy)]
pub struct Waker {
    pub type_id: u32,
}

impl Waker {
    pub fn wake(&self, sender: &EventSender) {
        let _ = sender.push_event(Event::User {
            timestamp: 0,
            window_id: 0,
            type_: self.type_id,
            code: 0,
            data1: std::ptr::null_mut(),
            data2: std::ptr::null_mut(),
        });
    }
}

pub fn spawn(cfg: IpcConfig, tx: Sender<IpcEvent>, sender: EventSender, waker: Waker) {
    if !cfg.enabled {
        return;
    }
    if cfg.token == "change-me" {
        eprintln!("[ipc] warning: using the default token, set ipc.token in config.toml");
    }
    let listener = match TcpListener::bind(&cfg.bind) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("[ipc] cannot bind {}: {e} (now-playing disabled)", cfg.bind);
            return;
        }
    };
    eprintln!("[ipc] listening on {}", cfg.bind);

    // EventSender is moved into one thread and shared through a channel of
    // wake requests, so per-connection threads stay simple.
    let (wake_tx, wake_rx) = std::sync::mpsc::channel::<()>();
    thread::spawn(move || {
        for () in wake_rx {
            waker.wake(&sender);
        }
    });

    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            if !peer_allowed(&stream, &cfg.allowed_ips) {
                continue;
            }
            let tx = tx.clone();
            let wake_tx = wake_tx.clone();
            let token = cfg.token.clone();
            thread::spawn(move || handle(stream, &token, tx, wake_tx));
        }
    });
}

fn peer_allowed(stream: &TcpStream, allowed: &[String]) -> bool {
    if allowed.is_empty() {
        return true;
    }
    match stream.peer_addr() {
        Ok(addr) => {
            let ok = allowed.iter().any(|ip| ip == &addr.ip().to_string());
            if !ok {
                eprintln!("[ipc] rejected connection from {}", addr.ip());
            }
            ok
        }
        Err(_) => false,
    }
}

fn handle(stream: TcpStream, token: &str, tx: Sender<IpcEvent>, wake: Sender<()>) {
    let peer = stream.peer_addr().map(|a| a.to_string()).unwrap_or_default();
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let env = match Envelope::from_line(&line) {
            Ok(e) => e,
            Err(e) => {
                eprintln!("[ipc] bad message from {peer}: {e}");
                continue;
            }
        };
        if env.token != token {
            eprintln!("[ipc] wrong token from {peer}, closing");
            break;
        }
        let ev = match env.payload {
            Payload::NowPlaying(mut np) => {
                // Decode here, not on the main thread, so the UI never stutters.
                let art = np.art_b64.take().and_then(|b64| match art::decode_b64(&b64, art::ART_SIZE) {
                    Ok(a) => Some(a),
                    Err(e) => {
                        eprintln!("[ipc] cover art from {peer}: {e}");
                        None
                    }
                });
                IpcEvent::NowPlaying(np, art)
            }
            Payload::Heartbeat => IpcEvent::Heartbeat,
        };
        if tx.send(ev).is_err() {
            break;
        }
        let _ = wake.send(());
    }
}
