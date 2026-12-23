//! The running instance of a program at a place of a way: find it, and end it through a handle.
//!
//! Pattern: Strategy ([`Instances`], one per way) + Null Object ([`NullInstances`]). An [`Instance`] is an opaque HANDLE (a pidfd on
//! Linux, a process handle on Windows), never a number a caller can act on: the proof that it is this user's, the right program and
//! not this very process runs THROUGH the handle, and so does the signal, so a process id that was reused cannot be hit. A system
//! that cannot prove it (Unix without pidfd) answers [`EndRefused::Unknown`]: the person is asked, nothing is ended.

use std::fmt;
use std::io;
use std::path::PathBuf;

use futures::future::LocalBoxFuture;

use crate::address::WayAddress;

/// What the instance to end must be besides "a process of this user".
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExpectedProgram {
    /// Only the user is proven (the server is older than the wire that names its program).
    SameUserOnly,
    /// The program file of the process must be this one (read through the handle).
    ProgramFile(PathBuf),
}

/// Why an instance was not ended: nothing was signalled in any of these cases.
#[derive(Debug)]
pub enum EndRefused {
    /// The system cannot prove who or what the process is: ask the person, never end it.
    Unknown,
    /// The process belongs to another user.
    OtherUser,
    /// The program file of the process is not the expected one.
    OtherProgram,
    /// The instance is this very process (or no process of its own).
    ThisProcess,
    /// The system refused or failed.
    System(io::Error),
}

impl fmt::Display for EndRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown => f.write_str("the system cannot prove which process this is"),
            Self::OtherUser => f.write_str("the process belongs to another user"),
            Self::OtherProgram => f.write_str("the process runs another program"),
            Self::ThisProcess => f.write_str("the server is this process"),
            Self::System(e) => e.fmt(f),
        }
    }
}

/// Pattern: Strategy - the server that runs at a place, held by a handle.
pub trait Instance {
    /// The number of the process, to SAY in a report only; nothing acts on it.
    fn number_for_report(&self) -> Option<u32>;

    /// Ends the instance in order (SIGTERM, the process handle's terminate) after proving, through the handle, that it is a process
    /// of this user, not this process, and `expected`. A process that is gone already counts as ended.
    ///
    /// # Errors
    /// [`EndRefused`]; nothing was signalled.
    fn end(&self, expected: &ExpectedProgram) -> Result<(), EndRefused>;
}

/// Pattern: Strategy - finds the running instance at a place.
pub trait Instances {
    /// The server running at `at`, held by a handle. `Ok(None)`: the way cannot tell (no instance is claimed).
    ///
    /// # Errors
    /// Nothing listens there, or the server is another user's.
    fn find(&self, at: &WayAddress) -> LocalBoxFuture<'_, io::Result<Option<Box<dyn Instance>>>>;
}

/// Pattern: Null Object - a way with no instances: nothing is found, so nothing is ended.
#[derive(Clone, Copy, Debug, Default)]
pub struct NullInstances;

impl Instances for NullInstances {
    fn find(&self, _at: &WayAddress) -> LocalBoxFuture<'_, io::Result<Option<Box<dyn Instance>>>> {
        Box::pin(std::future::ready(Ok(None)))
    }
}
