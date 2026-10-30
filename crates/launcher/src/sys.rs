//! System helpers for the Settings app: start-at-boot (systemd), commands,
//! and the Pi's LAN address. Everything degrades gracefully on the Mac.

use crate::config::PowerConfig;
use std::net::UdpSocket;
use std::process::Command;

/// Runs a command given as ["program", "arg", ...].
pub fn run(cmd: &[String]) -> Result<(), String> {
    let (prog, args) = cmd.split_first().ok_or("empty command")?;
    let status = Command::new(prog).args(args).status().map_err(|e| format!("{prog}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{} ({status})", cmd.join(" ")))
    }
}

/// Whether the launcher starts at boot. None when not on Linux or systemd
/// isn't usable (the setting then shows "Pi only").
pub fn boot_enabled(p: &PowerConfig) -> Option<bool> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let out = Command::new("systemctl").args(["is-enabled", &p.boot_service]).output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    match s.as_str() {
        "enabled" | "linked" | "enabled-runtime" | "linked-runtime" => Some(true),
        // "not-found": unit not linked yet; enabling links the installed file.
        "disabled" | "not-found" | "" => Some(false),
        _ => Some(false),
    }
}

/// Needs the sudoers rule installed by pi/install.sh.
pub fn set_boot(p: &PowerConfig, on: bool) -> Result<(), String> {
    let cmd: Vec<String> = if on {
        vec!["sudo".into(), "systemctl".into(), "enable".into(), p.boot_service_file.clone()]
    } else {
        vec!["sudo".into(), "systemctl".into(), "disable".into(), p.boot_service.clone()]
    };
    run(&cmd)
}

/// LAN IP used to reach the default route. Sends no packets (UDP connect
/// only selects a route).
pub fn local_ip() -> Option<String> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("8.8.8.8:80").ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_unspecified()).then(|| ip.to_string())
}
