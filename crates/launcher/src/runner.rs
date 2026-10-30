//! Runs external apps (RetroArch, ...) as a blocking child process.
//!
//! On the Pi there is a single KMS/DRM output, so the launcher must release
//! the display before the child starts and grab it again afterwards.
//! `main.rs` drops the SDL window and video subsystem around this call.

use crate::manifest::{AppEntry, Launch};

/// Runs ["program", "arg", ...] and waits for it.
pub fn run_cmd(cmd: &[String]) -> Result<(), String> {
    let (prog, args) = cmd.split_first().ok_or("empty command")?;
    eprintln!("[run] {}", cmd.join(" "));
    let status = Command::new(prog).args(args).status().map_err(|e| format!("{prog}: {e}"))?;
    eprintln!("[run] exited with {status}");
    if status.success() { Ok(()) } else { Err(format!("RetroArch ({status})")) }
}
use std::process::Command;

pub fn run_blocking(app: &AppEntry) -> Result<(), String> {
    let Launch::Command { program, program_macos, args, env } = &app.manifest.launch else {
        return Err("not a command app".into());
    };

    let program = if cfg!(target_os = "macos") {
        program_macos.as_deref().unwrap_or(program)
    } else {
        program
    };
    let program = app.expand(program);
    let args: Vec<String> = args.iter().map(|a| app.expand(a)).collect();

    eprintln!("[run] {} {}", program, args.join(" "));
    let status = Command::new(&program)
        .args(&args)
        .envs(env.iter().map(|(k, v)| (k, app.expand(v))))
        .current_dir(&app.dir)
        .status()
        .map_err(|e| format!("{}: {e}", app.manifest.name))?;

    eprintln!("[run] {} exited with {status}", app.manifest.name);
    if status.success() {
        Ok(())
    } else {
        Err(format!("{} exited ({status})", app.manifest.name))
    }
}
