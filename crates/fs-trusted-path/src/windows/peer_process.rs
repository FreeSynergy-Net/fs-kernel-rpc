//! Which process holds the other end of a pipe, and which program file it is: ONE open process handle, from which the id,
//! the image path and the owner SID are read. The handle stays inside the object, so whatever is done to the peer later
//! (judge it, end it) acts on the very process that was looked at, never on a number that may have been reused.
//!
//! Pattern: Value object with an owned resource (RAII handle) - the facts are read once from the one handle; the handle
//! lives as long as the facts do. The Windows side of what `SO_PEERCRED` plus `/proc/<pid>/exe` do on Unix.
//!
//! The pid is INFORMATION only (a log line, a message), never identity: use the object, not the number.
//! Fails closed: if the process cannot be opened, or one of its facts cannot be read, there is no object.
//!
//! The pid race (advisor review N1): the pipe names its peer by number, and between that answer and the one `OpenProcess`
//! another process may have taken the number. So after the open the object PROVES that the opened process is the peer
//! (a `Sighting`, rule in `proof.rs`): it began before the first question to the pipe, the pipe asked again still names the
//! same number, and the process still runs. A failed proof is `PeerNotProven` inside the `io::Error` (kind
//! `PermissionDenied`) and there is no object. Documented residual risk: a number reused BEFORE the first question is not
//! caught by the creation time; it is bounded by the owner SID and program file every caller compares on the same handle.
//!
//! Ending the process (`terminate`, card G1) lives in `peer_end.rs` and acts on this same handle, after the owner and the
//! program file have been compared with what the caller expects. The handle is opened ONCE. `of_client` / `of_server` open it
//! with the rights to query and to end; `of_client_to_judge` / `of_server_to_judge` (card N2) open it with the right to query
//! ONLY, for a caller that only judges: the system itself then refuses `terminate` on that object.

use std::io;
use std::os::windows::io::AsRawHandle;

use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, FILETIME, HANDLE};
use windows_sys::Win32::System::Pipes::{GetNamedPipeClientProcessId, GetNamedPipeServerProcessId};
use windows_sys::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_TERMINATE, QueryFullProcessImageNameW,
};

use super::sid::{Handle, Sid, token_of, who_of};
use crate::process::{Fill, ImagePath, ProcessId, fill_growing};
use crate::proof::{ConnectedAt, Moment, Sighting};

/// What `GetExitCodeProcess` reports for a process that has not ended (`STILL_ACTIVE`).
const STILL_ACTIVE_CODE: u32 = 259;

/// The rights to look at a process and to end it.
pub(super) const LOOK_AND_END: u32 = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE;
/// The right to look at a process, nothing more.
pub(super) const LOOK_ONLY: u32 = PROCESS_QUERY_LIMITED_INFORMATION;

/// The process on the other end of a pipe: id (information), program file and owner, from one process handle.
pub struct PeerProcess {
    // THE process: `terminate(self)` acts on this handle, never on a pid.
    pub(super) process: Handle,
    pid: ProcessId,
    pub(super) image: ImagePath,
    pub(super) owner: Sid,
}

impl PeerProcess {
    /// The process of the CLIENT of this pipe instance (asked again for every connection), opened with the rights to look at
    /// it and to end it.
    ///
    /// # Errors
    /// The pipe names no process, the process cannot be looked at (gone, or of somebody else), or it is not PROVEN to be the
    /// peer ([`PeerNotProven`](crate::PeerNotProven) in the error, see the type's doc): no object, fail closed.
    pub fn of_client(pipe: &impl AsRawHandle) -> io::Result<Self> {
        Self::identify(pipe.as_raw_handle(), client_pid, LOOK_AND_END, None)
    }

    /// The process of the SERVER of this pipe instance.
    ///
    /// # Errors
    /// As [`PeerProcess::of_client`].
    pub fn of_server(pipe: &impl AsRawHandle) -> io::Result<Self> {
        Self::identify(pipe.as_raw_handle(), server_pid, LOOK_AND_END, None)
    }

    /// As [`PeerProcess::of_client`], for a caller that only JUDGES the peer: the handle is opened with the right to query
    /// only, so a bug or a hijack of the judging path can never end the process (`terminate` on this object is refused by
    /// the system).
    ///
    /// # Errors
    /// As [`PeerProcess::of_client`].
    pub fn of_client_to_judge(pipe: &impl AsRawHandle) -> io::Result<Self> {
        Self::identify(pipe.as_raw_handle(), client_pid, LOOK_ONLY, None)
    }

    /// As [`PeerProcess::of_server`], for a caller that only judges (see [`PeerProcess::of_client_to_judge`]).
    ///
    /// # Errors
    /// As [`PeerProcess::of_client`].
    pub fn of_server_to_judge(pipe: &impl AsRawHandle) -> io::Result<Self> {
        Self::identify(pipe.as_raw_handle(), server_pid, LOOK_ONLY, None)
    }

    /// As [`PeerProcess::of_client`], for the SERVER that ACCEPTED the connection at `connected_at` (it names the client's process): a process that began
    /// after that moment cannot be the client, so it is refused ([`PeerNotProven::BeganLater`](crate::PeerNotProven)) even if
    /// the number was reused before the first question to the pipe. Take the moment with [`ConnectedAt::now`] right at the accept.
    ///
    /// # Errors
    /// As [`PeerProcess::of_client`].
    pub fn of_client_since(pipe: &impl AsRawHandle, connected_at: ConnectedAt) -> io::Result<Self> {
        Self::identify(
            pipe.as_raw_handle(),
            client_pid,
            LOOK_AND_END,
            Some(connected_at),
        )
    }

    /// As [`PeerProcess::of_client_since`], for a caller that only judges (see [`PeerProcess::of_client_to_judge`]): the vault
    /// that accepted a client uses this.
    ///
    /// # Errors
    /// As [`PeerProcess::of_client`].
    pub fn of_client_to_judge_since(
        pipe: &impl AsRawHandle,
        connected_at: ConnectedAt,
    ) -> io::Result<Self> {
        Self::identify(
            pipe.as_raw_handle(),
            client_pid,
            LOOK_ONLY,
            Some(connected_at),
        )
    }

    /// The id the system measured on the connection. Information only: it may belong to another process by now.
    #[must_use]
    pub fn pid(&self) -> ProcessId {
        self.pid
    }

    /// The program file, read from the process handle (not from anything the peer says).
    #[must_use]
    pub fn image(&self) -> &ImagePath {
        &self.image
    }

    /// The user the process runs as, read from the token of the same handle.
    #[must_use]
    pub fn owner(&self) -> &Sid {
        &self.owner
    }

    /// Does the process run as this user? Tell, don't ask: the object decides with its own SID.
    #[must_use]
    pub fn runs_as(&self, who: &Sid) -> bool {
        self.owner.equals(who)
    }

    /// The ONE place that opens the process by its number: once, here, and then the proof that it is the peer.
    /// `connected_at` is when the server accepted the connection, if the caller knows it (the bound of the proof, see `proof.rs`).
    /// `ask` is how the pipe is asked for its peer's number (twice: before the open and after it).
    pub(super) fn identify(
        pipe: HANDLE,
        mut ask: impl FnMut(HANDLE) -> io::Result<u32>,
        rights: u32,
        connected_at: Option<ConnectedAt>,
    ) -> io::Result<Self> {
        // The clock BEFORE the first question: a process that began after it cannot be the peer the pipe named.
        let asked_at = now();
        let named = ProcessId::new(ask(pipe)?)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "the pipe names no process"))?;
        let process = open_process_with(named, rights)?;
        let sighting = Sighting {
            named,
            named_again: ask(pipe).ok().and_then(ProcessId::new),
            began: began_of(process.0)?,
            asked_at,
            connected_at: connected_at.and(None::<ConnectedAt>),
            running: is_running(process.0)?,
        };
        sighting.prove()?;
        Self::from_handle(named, process)
    }

    /// Read the facts from `process` and from nothing else; `pid` is only what is shown.
    pub(super) fn from_handle(pid: ProcessId, process: Handle) -> io::Result<Self> {
        let image = image_of(process.0)?;
        let owner = who_of(&token_of(process.0)?)?.user;
        Ok(Self {
            process,
            pid,
            image,
            owner,
        })
    }
}

fn client_pid(pipe: HANDLE) -> io::Result<u32> {
    let mut raw = 0_u32;
    if unsafe { GetNamedPipeClientProcessId(pipe, &raw mut raw) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(raw)
}

fn server_pid(pipe: HANDLE) -> io::Result<u32> {
    let mut raw = 0_u32;
    if unsafe { GetNamedPipeServerProcessId(pipe, &raw mut raw) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(raw)
}

impl ConnectedAt {
    /// The moment now, on the precise system clock. A server takes it right when it accepts a connection and later gives it to
    /// `PeerProcess::of_client_since` / `of_client_to_judge_since`.
    #[must_use]
    pub fn now() -> Self {
        Self(now())
    }
}

/// The system clock now, in the unit process start times use. The PRECISE clock: the plain one lags up to a tick (about 16 ms)
/// behind the real time, so a peer that began just before the question could look younger than the question.
fn now() -> Moment {
    let mut time = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    unsafe { GetSystemTimePreciseAsFileTime(&raw mut time) };
    Moment::from_halves(time.dwHighDateTime, time.dwLowDateTime)
}

/// When the process began, from the process handle.
fn began_of(process: HANDLE) -> io::Result<Moment> {
    let zero = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let (mut created, mut ended, mut kernel, mut user) = (zero, zero, zero, zero);
    let read = unsafe {
        GetProcessTimes(
            process,
            &raw mut created,
            &raw mut ended,
            &raw mut kernel,
            &raw mut user,
        )
    };
    if read == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(Moment::from_halves(
        created.dwHighDateTime,
        created.dwLowDateTime,
    ))
}

/// Has the process not ended? (A process that ended with the code 259 looks running; the other two facts still stand.)
fn is_running(process: HANDLE) -> io::Result<bool> {
    let mut code = 0_u32;
    if unsafe { GetExitCodeProcess(process, &raw mut code) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(code == STILL_ACTIVE_CODE)
}

/// Opens the process with the rights to look and to end (the tests build objects from a handle they choose).
#[cfg(test)]
pub(super) fn open_process(pid: ProcessId) -> io::Result<Handle> {
    open_process_with(pid, LOOK_AND_END)
}

fn open_process_with(pid: ProcessId, rights: u32) -> io::Result<Handle> {
    let process = unsafe { OpenProcess(rights, 0, pid.number()) };
    if process.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(Handle(process))
}

fn image_of(process: HANDLE) -> io::Result<ImagePath> {
    let text = fill_growing(|buffer| {
        let mut size = u32::try_from(buffer.len()).unwrap_or(u32::MAX);
        // Flags 0: the Win32 path format. On success `size` is the length without the closing NUL.
        if unsafe { QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &raw mut size) }
            != 0
        {
            return Fill::Done(size as usize);
        }
        let error = io::Error::last_os_error();
        if error.raw_os_error() == i32::try_from(ERROR_INSUFFICIENT_BUFFER).ok() {
            Fill::TooSmall
        } else {
            Fill::Failed(error)
        }
    })?;
    ImagePath::from_wide(&text)
}
