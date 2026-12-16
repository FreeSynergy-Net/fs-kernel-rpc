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
//! Ending the process (`terminate`, card G1) lives in `peer_end.rs` and acts on this same handle, after the owner and the
//! program file have been compared with what the caller expects. The handle is opened ONCE, with the rights to query and to end.

use std::io;
use std::os::windows::io::AsRawHandle;

use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, HANDLE};
use windows_sys::Win32::System::Pipes::{GetNamedPipeClientProcessId, GetNamedPipeServerProcessId};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, QueryFullProcessImageNameW,
};

use super::sid::{Handle, Sid, token_of, who_of};
use crate::process::{Fill, ImagePath, ProcessId, fill_growing};

/// The process on the other end of a pipe: id (information), program file and owner, from one process handle.
pub struct PeerProcess {
    // THE process: `terminate(self)` acts on this handle, never on a pid.
    pub(super) process: Handle,
    pid: ProcessId,
    pub(super) image: ImagePath,
    pub(super) owner: Sid,
}

impl PeerProcess {
    /// The process of the CLIENT of this pipe instance (asked again for every connection).
    ///
    /// # Errors
    /// The pipe names no process, or the process cannot be looked at (gone, or of somebody else): no object, fail closed.
    pub fn of_client(pipe: &impl AsRawHandle) -> io::Result<Self> {
        let mut raw = 0_u32;
        if unsafe { GetNamedPipeClientProcessId(pipe.as_raw_handle(), &raw mut raw) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Self::open(raw)
    }

    /// The process of the SERVER of this pipe instance.
    ///
    /// # Errors
    /// As [`PeerProcess::of_client`].
    pub fn of_server(pipe: &impl AsRawHandle) -> io::Result<Self> {
        let mut raw = 0_u32;
        if unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle(), &raw mut raw) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Self::open(raw)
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

    /// The ONE place that opens the process by its number: once, here.
    fn open(raw: u32) -> io::Result<Self> {
        let pid = ProcessId::new(raw)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "the pipe names no process"))?;
        let process = open_process(pid)?;
        Self::from_handle(pid, process)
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

pub(super) fn open_process(pid: ProcessId) -> io::Result<Handle> {
    let process = unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE,
            0,
            pid.number(),
        )
    };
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
