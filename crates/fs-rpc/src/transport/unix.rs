//! The per-system places and process jobs of Unix that stay in the door until the OS parts take them: the file next to a socket,
//! the data folder, the server's process and the stop signal. The Unix socket itself (listen, accept, connect) is the way of the
//! crate `fs-os-unix-way`; the door is handed it.
//!
//! Pattern: Facade (small free functions, one per job).

use std::future::Future;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use rustix::io::Errno;

use super::unix_dir::prepare_private;
use crate::datadir::DataDirError;
use crate::way::Reach;

pub(crate) fn companion(socket: &Path, extension: &str) -> PathBuf {
    socket.with_extension(extension)
}

pub(crate) fn default_data_dir(program: &str) -> Option<PathBuf> {
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    let base = set("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| set("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(base.join("freesynergy").join(program))
}

pub(crate) fn prepare_data_dir(dir: &Path) -> Result<PathBuf, DataDirError> {
    prepare_private(dir)
}

/// The process id of the server at `reach`, as the system measured it on the connection (`None` where it measured none).
pub(crate) async fn server_pid(reach: &Reach) -> io::Result<Option<u32>> {
    let link = reach.connect().await?;
    let caller = link.caller().map_err(io::Error::other)?;
    Ok(caller.pid())
}

pub(crate) fn terminate(pid: u32) -> io::Result<()> {
    // Never this process (a `serve()` server in the same process has our own PID), never init or a process group.
    if pid <= 1 || i32::try_from(pid) == Ok(rustix::process::getpid().as_raw_pid()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the server is this process (or not a process of its own)",
        ));
    }
    // Only a process of this user (the pid came from peer credentials a moment ago and may have been reused since).
    #[cfg(target_os = "linux")]
    match std::fs::metadata(format!("/proc/{pid}")) {
        Ok(meta) if meta.uid() != rustix::process::geteuid().as_raw() => {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "the process belongs to another user",
            ));
        }
        _ => {} // gone (SRCH below) or this user's
    }
    let pid = i32::try_from(pid)
        .ok()
        .and_then(rustix::process::Pid::from_raw)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "not a process"))?;
    match rustix::process::kill_process(pid, rustix::process::Signal::TERM) {
        // No such process: it ended between the lookup and the signal, which is what was wanted.
        Ok(()) | Err(Errno::SRCH) => Ok(()),
        Err(e) => Err(e.into()),
    }
}

pub(crate) fn stop_signal() -> io::Result<impl Future<Output = ()>> {
    // `signal` registers at once; `tokio::signal::ctrl_c()` would only register when first polled, and a stop that comes
    // while the program opens its store must reach the clean shutdown, not kill the process.
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let mut int = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())?;
    Ok(async move {
        tokio::select! {
            _ = int.recv() => {}
            _ = term.recv() => {}
        }
    })
}
