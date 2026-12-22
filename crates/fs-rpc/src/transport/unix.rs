//! Where a program listens, on Unix: a Unix socket. Besides the way itself (`unix_way.rs`), the per-system places and process jobs of Unix.
//!
//! Pattern: Factory + RAII — [`bind_socket`] builds a [`BoundSocket`]: a lock file held for the life
//! of the process decides who owns the path, so two starts cannot both win. Only a socket nobody
//! answers on is ever removed; dropping the [`BoundSocket`] removes the socket while still holding
//! the lock, so it can never remove a successor's.

use std::fs::{File, OpenOptions, TryLockError};
use std::future::Future;
use std::io;
use std::os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use rustix::io::Errno;
use tokio::net::{UnixListener, UnixStream};

use futures::future::LocalBoxFuture;

use fs_kernel_trusted_path::create_private;

use super::unix_dir::{check_ancestors, prepare_private};
use crate::datadir::DataDirError;
use fs_kernel_way::{Arrival, Link, Listener};

/// `$XDG_RUNTIME_DIR/freesynergy/<program>.sock`, the same place for every program.
#[must_use]
pub(crate) fn default_socket(program: &str) -> Option<PathBuf> {
    socket_in(std::env::var_os("XDG_RUNTIME_DIR"), program)
}

/// [`default_socket`] under the runtime folder `dir` (the variable's value).
fn socket_in(dir: Option<std::ffi::OsString>, program: &str) -> Option<PathBuf> {
    // An empty variable counts as unset (XDG Base Directory).
    let dir = dir.filter(|d| !d.is_empty())?;
    Some(
        PathBuf::from(dir)
            .join("freesynergy")
            .join(format!("{program}.sock")),
    )
}

/// A bound socket, owned by this process until dropped.
#[derive(Debug)]
pub struct BoundSocket {
    listener: UnixListener,
    path: PathBuf,
    _lock: File,
}

impl Drop for BoundSocket {
    fn drop(&mut self) {
        // Nothing to do if it is gone already; the fields, and with them the lock, drop after this.
        let _ = std::fs::remove_file(&self.path);
    }
}

fn already_running(path: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::AddrInUse,
        format!("already running on {}", path.display()),
    )
}

fn refuse(d: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!("{} must be writable by this user alone", d.display()),
    )
}

/// Reading is harmless, the socket is 0600; writing in the directory is not. Answers the canonical
/// path, the one that was checked and is the one to use.
fn prepare_directory(dir: &Path) -> io::Result<PathBuf> {
    create_private(dir)?;
    let dir = dir.canonicalize()?;
    let meta = std::fs::metadata(&dir)?;
    if meta.uid() != rustix::process::geteuid().as_raw() || meta.mode() & 0o022 != 0 {
        return Err(refuse(&dir));
    }
    check_ancestors(&dir)?;
    Ok(dir)
}

fn take_lock(path: &Path) -> io::Result<File> {
    let mut name = path.as_os_str().to_owned();
    name.push(".lock");
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(PathBuf::from(name))?;
    match lock.try_lock() {
        Ok(()) => Ok(lock),
        Err(TryLockError::WouldBlock) => Err(already_running(path)),
        Err(TryLockError::Error(e)) => Err(e),
    }
}

/// Remove what is at `path` only if it is a socket that really has nobody behind it.
async fn clear_stale(path: &Path) -> io::Result<()> {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    if !meta.file_type().is_socket() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("{} exists and is not a socket", path.display()),
        ));
    }
    match UnixStream::connect(path).await {
        Ok(_) => Err(already_running(path)),
        Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => std::fs::remove_file(path),
        Err(e) => Err(e),
    }
}

/// Bind the socket.
///
/// # Errors
/// A live server owns it (`AddrInUse`), something else is at the path, others can write in the
/// directory, or the file system refuses.
pub(crate) async fn bind_socket(path: &Path) -> io::Result<BoundSocket> {
    let dir = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let name = path.file_name().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{} has no name", path.display()),
        )
    })?;
    let path = prepare_directory(dir)?.join(name);
    let lock = take_lock(&path)?;
    clear_stale(&path).await?;
    let listener = UnixListener::bind(&path)?;
    std::fs::set_permissions(&path, PermissionsExt::from_mode(0o600))?;
    Ok(BoundSocket {
        listener,
        path,
        _lock: lock,
    })
}

fn is_me(stream: &UnixStream) -> bool {
    let me = rustix::process::geteuid().as_raw();
    stream.peer_cred().is_ok_and(|c| c.uid() == me)
}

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

pub(crate) async fn server_pid(path: &Path) -> io::Result<Option<u32>> {
    let stream = connect(path).await?;
    Ok(stream
        .peer_cred()?
        .pid()
        .and_then(|p| u32::try_from(p).ok()))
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

pub(crate) async fn connect(path: &Path) -> io::Result<UnixStream> {
    let stream = UnixStream::connect(path).await?;
    if !is_me(&stream) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("{} is served by another user", path.display()),
        ));
    }
    Ok(stream)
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

impl Listener for BoundSocket {
    fn accept(&self) -> LocalBoxFuture<'_, io::Result<Arrival<Box<dyn Link>>>> {
        Box::pin(async move {
            Ok(match self.listener.accept().await {
                Ok((stream, _)) if is_me(&stream) => {
                    Arrival::Peer(Box::new(stream) as Box<dyn Link>)
                }
                Ok(_) => Arrival::Skip,
                Err(e) => match Errno::from_io_error(&e) {
                    Some(Errno::CONNABORTED) => Arrival::Skip,
                    Some(Errno::MFILE | Errno::NFILE | Errno::NOMEM | Errno::NOBUFS) => {
                        Arrival::Pause
                    }
                    _ => return Err(e),
                },
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::socket_in;

    #[test]
    fn a_runtime_folder_is_the_place_and_an_empty_or_missing_one_is_none() {
        assert_eq!(
            socket_in(Some("/run/u".into()), "x").as_deref(),
            Some(std::path::Path::new("/run/u/freesynergy/x.sock"))
        );
        assert!(socket_in(Some(OsString::new()), "x").is_none());
        assert!(socket_in(None, "x").is_none());
    }
}
