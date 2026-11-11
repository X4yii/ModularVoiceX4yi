use std::fs::OpenOptions;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context as AnyhowContext, Result};
use mvx_core::socket_path;
use mvx_ipc::Client;

pub fn find_binary(name: &str) -> Option<PathBuf> {
    if let Some(candidate) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(name)))
        .filter(|path| path.is_file())
    {
        return Some(candidate);
    }
    std::env::var_os("PATH").and_then(|path| {
        std::env::split_paths(&path)
            .map(|dir| dir.join(name))
            .find(|candidate| candidate.is_file())
    })
}

pub fn have_command(name: &str) -> bool {
    find_binary(name).is_some()
}

pub fn spawn_detached(program: &Path, log_name: &str) -> Result<()> {
    let _ = mvx_core::paths::ensure_runtime_dir();
    let log_path = mvx_core::runtime_dir().join(log_name);
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .ok();

    let mut command = if let Some(setsid) = find_binary("setsid") {
        let mut command = Command::new(setsid);
        command.arg(program);
        command
    } else {
        Command::new(program)
    };
    command.stdin(Stdio::null());
    if let Some(log) = log {
        let log2 = log.try_clone().ok();
        command.stderr(log);
        if let Some(log2) = log2 {
            command.stdout(log2);
        }
    } else {
        command.stderr(Stdio::null()).stdout(Stdio::null());
    }

    let mut child = command
        .spawn()
        .with_context(|| format!("no se pudo ejecutar {}", program.display()))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub fn start_daemon() -> Result<()> {
    let program = find_binary("mvxd").context("no se encontro mvxd en PATH")?;
    spawn_detached(&program, "mvxd.log").context("no se pudo iniciar mvxd")
}

pub fn start_tray() -> Result<()> {
    let program = find_binary("mvx-tray").context("no se encontro mvx-tray")?;
    spawn_detached(&program, "mvx-tray.log").context("no se pudo iniciar mvx-tray")
}

pub fn connect_or_start() -> Result<Client> {
    let path = socket_path();
    if let Ok(client) = Client::connect(&path) {
        return Ok(client);
    }

    if !mvx_core::is_instance_locked("mvxd.lock") {
        start_daemon()?;
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut last_err = None;
    while Instant::now() < deadline {
        match Client::connect(&path) {
            Ok(mut client) => {
                let _ = client.hello();
                return Ok(client);
            }
            Err(err) => last_err = Some(err),
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(anyhow::anyhow!(
        "no se pudo contactar a mvxd en {}: {}",
        path.display(),
        last_err
            .map(|e| e.to_string())
            .unwrap_or_else(|| "timeout".into())
    ))
}

