//! The proof that a process opened by a number IS the process the pipe named: the rule, without any system call, so it is
//! tested on every platform. The Windows object `PeerProcess` collects the facts and asks this.
//!
//! Pattern: Specification - a [`Sighting`] (what was measured around the one `OpenProcess`) says yes, or says which fact does
//! not fit ([`PeerNotProven`]); it holds no state beyond the measurement.
//!
//! The race: a pipe names its peer by number, and a number can be reused the moment its process ends. Between "the pipe
//! said N" and "N was opened" another process may have taken N. What a sighting must show, all three:
//! 1. the opened process began BEFORE the first question to the pipe (a reuse inside that window began after it);
//! 2. the pipe, asked AGAIN after the open, still names the same number (a pipe that can no longer be asked, or names another number, is refused; a closed peer end alone does not change the answer);
//! 3. the opened process is still running (a peer that has gone is not the peer to judge).
//!
//! The clock is the system's precise clock; process start times are only as fine as the system keeps them (a tick, about 16 ms),
//! so a number reused within a tick of the question can still pass rule 1; rules 2 and 3 and the owner/program checks stand.
//! What remains: a number reused BEFORE the first question (the pipe keeps naming the dead peer's number) is not caught by 1;
//! 2 and 3 make it unlikely, not impossible. That rest is bounded by the checks every caller makes on the same handle (owner
//! SID, program file): a stranger must also run as the expected user from the expected file.
#![cfg_attr(not(windows), allow(dead_code))]

use std::fmt;

use crate::process::ProcessId;

/// A point in time, in the system's own steps (100 ns since 1601, the Windows file time). Only compared, never shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Moment(u64);

impl Moment {
    /// The moment the system reported (two 32-bit halves, as `FILETIME` holds them).
    pub(crate) fn from_halves(high: u32, low: u32) -> Self {
        Self((u64::from(high) << 32) | u64::from(low))
    }
}

/// Why the opened process is not shown to be the peer of the pipe. Fail closed: there is no `PeerProcess` then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PeerNotProven {
    /// The process began after the pipe was first asked: the number was reused in between.
    BeganLater,
    /// The pipe can no longer be asked, or names another number than before: the answer cannot be trusted.
    PipeChanged,
    /// The opened process has already ended.
    Ended,
}

impl fmt::Display for PeerNotProven {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::BeganLater => "the process began after the pipe named it (the number was reused)",
            Self::PipeChanged => "the pipe no longer names the same peer",
            Self::Ended => "the process has already ended",
        })
    }
}

impl std::error::Error for PeerNotProven {}

impl PeerNotProven {
    /// Is this io error the refusal of the proof? (The error of `PeerProcess::of_client` / `of_server` carries it.)
    #[must_use]
    pub fn in_error(error: &std::io::Error) -> Option<&Self> {
        error.get_ref()?.downcast_ref::<Self>()
    }
}

impl From<PeerNotProven> for std::io::Error {
    fn from(why: PeerNotProven) -> Self {
        Self::new(std::io::ErrorKind::PermissionDenied, why)
    }
}

/// What was measured around the ONE open of the peer process.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sighting {
    /// The number the pipe named at the first question.
    pub(crate) named: ProcessId,
    /// What the pipe named when asked again after the open; `None` if the question failed (no longer connected).
    pub(crate) named_again: Option<ProcessId>,
    /// When the opened process began (read from the opened handle).
    pub(crate) began: Moment,
    /// The clock, read just BEFORE the first question to the pipe.
    pub(crate) asked_at: Moment,
    /// Whether the opened process had not ended when looked at after the open.
    pub(crate) running: bool,
}

impl Sighting {
    /// Is the opened process shown to be the peer?
    ///
    /// # Errors
    /// The first fact that does not fit.
    pub(crate) fn prove(&self) -> Result<(), PeerNotProven> {
        if self.named_again != Some(self.named) {
            return Err(PeerNotProven::PipeChanged);
        }
        if self.began > self.asked_at {
            return Err(PeerNotProven::BeganLater);
        }
        if !self.running {
            return Err(PeerNotProven::Ended);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u32) -> ProcessId {
        ProcessId::new(n).unwrap()
    }

    fn good() -> Sighting {
        Sighting {
            named: id(10),
            named_again: Some(id(10)),
            began: Moment::from_halves(1, 100),
            asked_at: Moment::from_halves(1, 200),
            running: true,
        }
    }

    #[test]
    fn a_consistent_sighting_is_proven() {
        assert_eq!(good().prove(), Ok(()));
        // Began in the very same step as the question: not later.
        let same = Sighting {
            began: good().asked_at,
            ..good()
        };
        assert_eq!(same.prove(), Ok(()));
    }

    #[test]
    fn a_process_that_began_after_the_question_is_a_reused_number() {
        let late = Sighting {
            began: Moment::from_halves(1, 201),
            ..good()
        };
        assert_eq!(late.prove(), Err(PeerNotProven::BeganLater));
        // The high half counts too.
        let later = Sighting {
            began: Moment::from_halves(2, 0),
            ..good()
        };
        assert_eq!(later.prove(), Err(PeerNotProven::BeganLater));
    }

    #[test]
    fn a_pipe_that_names_another_number_or_none_is_refused() {
        let other = Sighting {
            named_again: Some(id(11)),
            ..good()
        };
        assert_eq!(other.prove(), Err(PeerNotProven::PipeChanged));
        let none = Sighting {
            named_again: None,
            ..good()
        };
        assert_eq!(none.prove(), Err(PeerNotProven::PipeChanged));
    }

    #[test]
    fn a_process_that_has_ended_is_refused() {
        let gone = Sighting {
            running: false,
            ..good()
        };
        assert_eq!(gone.prove(), Err(PeerNotProven::Ended));
    }

    #[test]
    fn the_refusal_travels_in_the_io_error_and_is_found_again() {
        let error: std::io::Error = PeerNotProven::BeganLater.into();
        assert_eq!(
            PeerNotProven::in_error(&error),
            Some(&PeerNotProven::BeganLater)
        );
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        let plain = std::io::Error::other("x");
        assert_eq!(PeerNotProven::in_error(&plain), None);
    }
}
