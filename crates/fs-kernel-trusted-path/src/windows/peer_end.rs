//! Ending the process on the other end of a pipe, from the SAME handle the facts were read from.
//!
//! Pattern: Specification ([`PeerExpectation`]: who and which program the caller expects) + Command on a held resource
//! (`PeerProcess::terminate(self)` consumes the object: the process is looked at and ended through one handle, once).
//!
//! The MUST (advisors, WIN-HOST G1): never end a process by a bare pid. A Windows pid can be reused the moment its process
//! ends, so it is information only. Here the owner SID and the program file are compared with the expectation on the handle
//! that is then given to `TerminateProcess`; if either differs, or this is the calling process itself, nothing is ended
//! (fail closed) and the answer says why.

use std::fmt;
use std::io;

use windows_sys::Win32::System::Threading::{GetCurrentProcessId, GetProcessId, TerminateProcess};

use super::peer_process::PeerProcess;
use super::sid::{Sid, me};
use crate::process::{ImagePath, ProcessId};

/// The exit code a process ended this way reports (the system needs some number; nothing reads it).
const ENDED_BY_US: u32 = 1;

/// Who and which program the caller expects on the other end: the owner and the program file, both from the caller, never
/// from the peer.
#[derive(Clone, Debug)]
pub struct PeerExpectation {
    owner: Sid,
    image: ImagePath,
}

impl PeerExpectation {
    /// The expectation of `owner` running `image`.
    #[must_use]
    pub fn new(owner: Sid, image: ImagePath) -> Self {
        Self { owner, image }
    }

    /// The expectation "this user (the one this process runs as) runs `image`": what a program expects of its own server.
    ///
    /// # Errors
    /// The user of this process cannot be read.
    pub fn of_me(image: ImagePath) -> io::Result<Self> {
        Ok(Self::new(me()?.user.clone(), image))
    }
}

/// A process that was asked to end. The system finishes the end by itself; whoever needs it gone watches for it (the pipe
/// name becomes free).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ended {
    pid: ProcessId,
}

impl Ended {
    /// The id the process had on the connection. Information only.
    #[must_use]
    pub fn pid(&self) -> ProcessId {
        self.pid
    }
}

/// Why nothing was ended.
#[derive(Debug)]
#[non_exhaustive]
pub enum EndRefused {
    /// The process runs as somebody else than expected.
    OtherOwner,
    /// The process runs another program file than expected.
    OtherImage,
    /// The process is the calling process itself.
    ThisProcess,
    /// The system refused or failed to end it.
    System(io::Error),
}

impl fmt::Display for EndRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OtherOwner => f.write_str("the process runs as another user than expected"),
            Self::OtherImage => f.write_str("the process runs another program file than expected"),
            Self::ThisProcess => f.write_str("the process is this process"),
            Self::System(e) => write!(f, "the system did not end the process: {e}"),
        }
    }
}

impl std::error::Error for EndRefused {}

impl PeerProcess {
    /// Ends the process, if its owner and program file are what `expected` says. The checks and the ending use the ONE handle
    /// this object holds; the pid is never looked up again.
    ///
    /// # Errors
    /// [`EndRefused`]: another owner, another program file, this very process, or the system's refusal. Nothing was ended.
    pub fn terminate(self, expected: &PeerExpectation) -> Result<Ended, EndRefused> {
        if !self.runs_as(&expected.owner) {
            return Err(EndRefused::OtherOwner);
        }
        if !self.image().is_same_file_as(&expected.image) {
            return Err(EndRefused::OtherImage);
        }
        // Asked of the handle, not of the shown number: a server inside this very process is never ended.
        if unsafe { GetProcessId(self.process.0) == GetCurrentProcessId() } {
            return Err(EndRefused::ThisProcess);
        }
        if unsafe { TerminateProcess(self.process.0, ENDED_BY_US) } == 0 {
            return Err(EndRefused::System(io::Error::last_os_error()));
        }
        Ok(Ended { pid: self.pid() })
    }
}
