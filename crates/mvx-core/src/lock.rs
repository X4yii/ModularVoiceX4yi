use std::fs;

/// Exclusive single-instance lock backed by `flock(2)`. The kernel releases
/// the lock automatically when the holding process exits or crashes, so a
/// crash never leaves a stale PID behind.
pub struct InstanceLock {
    _file: fs::File,
}

pub fn acquire_instance_lock(lock_name: &str) -> anyhow::Result<Option<InstanceLock>> {
    use anyhow::Context;
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    use std::os::unix::io::AsRawFd;

    let dir = crate::paths::ensure_runtime_dir().context("no se pudo crear el directorio de ejecución")?;
    let path = dir.join(lock_name);
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(&path)
        .with_context(|| format!("no se pudo abrir {}", path.display()))?;

    let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc != 0 {
        let err = std::io::Error::last_os_error();
        if err.raw_os_error() == Some(libc::EWOULDBLOCK) {
            return Ok(None);
        }
        return Err(err).with_context(|| format!("no se pudo bloquear {}", path.display()));
    }

    let _ = file.set_len(0);
    let mut handle = &file;
    let _ = writeln!(handle, "{}", std::process::id());

    Ok(Some(InstanceLock { _file: file }))
}

pub fn is_instance_locked(lock_name: &str) -> bool {
    use std::os::unix::io::AsRawFd;

    let path = crate::paths::runtime_dir().join(lock_name);
    let Ok(file) = fs::OpenOptions::new().read(true).open(&path) else {
        return false;
    };
    let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc == 0 {
        unsafe {
            libc::flock(file.as_raw_fd(), libc::LOCK_UN);
        }
        false
    } else {
        std::io::Error::last_os_error().raw_os_error() == Some(libc::EWOULDBLOCK)
    }
}

