//! One start at a time: the lock `ensure_single` holds from the first look at the socket until it has its connection (Windows).
//!
//! Pattern: Guard (RAII: the lock is held as long as the value lives) over the Strategy [`StartGate`] (one gate per system: a named
//! mutex of the person's session on Windows, a fake in the tests) + Value object ([`SessionName`]). Two starters of the same
//! program, of the same person, in the same session meet here: the second waits until the first has started the server (or given
//! up) and then finds it, so there are never two servers of one program from two launches at the same moment. The lock is
//! about the START only: it says nothing of who may talk to the server (the pipe's rights do that). A lock the system does not let us
//! open is never "taken over": the call fails (fail closed). Residual, named: the name is predictable, so another user of the same
//! session can create it first and block the starts of that program for this person (until the limit of the call, or an error); that is
//! a denial of the start, never a way to be served (card C1: a squat-proof lock).

use std::io;
use std::path::Path;
use std::time::Duration;

use crate::transport::Owner;
use crate::transport::encode::encode;

/// The folder of names that belongs to the person's session (Windows: `Local\`). A fact of the system, not a choice.
pub(super) const SESSION_SCOPE: &str = r"Local\";
/// What every lock of this suite is called after the scope: a changeable default (named data, not a literal in each place).
pub(super) const LOCK_STEM: &str = "freesynergy-single-";
/// How often a waiting starter looks at the lock again.
pub(super) const LOOK_EVERY: Duration = Duration::from_millis(25);

/// The name of the lock of one program of one person: the owner and the socket, encoded together so no two differ by accident.
/// Pattern: Value object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SessionName(String);

impl SessionName {
    /// The lock of the program that listens on `socket`, for `owner`.
    pub(super) fn of(owner: &Owner, socket: &Path) -> Self {
        let both = format!("{}\0{}", owner.id(), socket.to_string_lossy());
        Self(format!("{SESSION_SCOPE}{LOCK_STEM}{}", encode(&both)))
    }

    /// The name as the system wants it.
    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
}

/// A gate that lets one holder through at a time. Pattern: Strategy.
pub(super) trait StartGate {
    /// What is held; the lock is let go when it is dropped.
    type Held;

    /// Try once, without waiting: `Some` if the lock is ours now.
    ///
    /// # Errors
    /// The system refuses (for example the name belongs to somebody else).
    fn try_take(&self, name: &SessionName) -> io::Result<Option<Self::Held>>;
}

/// Wait for the lock, looking every [`LOOK_EVERY`]. It has no limit of its own: the caller's time limit ends it.
///
/// # Errors
/// The gate refuses; nothing is held then.
pub(super) async fn take<G: StartGate>(gate: &G, name: &SessionName) -> io::Result<G::Held> {
    loop {
        if let Some(held) = gate.try_take(name)? {
            return Ok(held);
        }
        tokio::time::sleep(LOOK_EVERY).await;
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
