//! `ensure_single` where there is no `/proc` (Windows): ONE START AT A TIME under a named mutex of the person's session, then the
//! handshake. A server that holds the pipe and does not answer is reported (`server-unresponsive`, `why` = `unsupported`),
//! nothing is ended yet.
//!
//! Pattern: Template method (take the start lock -> handshake, which starts the server through the program's `ServerStarter`) +
//! Guard (`session::take`, the Windows gate is `mutex::NamedMutex`). The same names as the Unix `single` module, so a program
//! compiles everywhere. The types of the error are the Unix ones (`error.rs`, shared by path). Not there yet, and said so: ending
//! a hanging server on Windows (the Unix side looks at the process through `/proc` and a `pidfd`; Windows needs its own proof of
//! "this program, this user, the same process" before any end): a card in the repo's checklist.

#[path = "single/ask.rs"]
mod ask;
#[cfg(test)]
#[path = "single/ask_tests.rs"]
mod ask_tests;
#[path = "single/error.rs"]
mod error;
#[path = "single/mutex.rs"]
mod mutex;
#[path = "single/session.rs"]
mod session;
#[path = "single/stuck.rs"]
mod stuck;
#[cfg(test)]
#[path = "single/stuck_tests.rs"]
mod stuck_tests;

use std::io;
use std::path::Path;
use std::time::Duration;

use capnp::capability::FromClientHook;

pub use ask::{AskPolicy, SingleOptions, has_surface, surface_from};
pub use error::{CHOICE_TOKENS, Choices, SingleError, Stuck, TakenOver, WHY_TOKENS};

use crate::transport::Owner;
use crate::{
    Connection, Expected, HandshakeError, RestartTimes, ServerStarter, connect_matching_with,
};
use mutex::NamedMutex;
use session::{SessionName, take};

/// The limits of `ensure_single` (here: the handshake and the whole call).
#[derive(Clone, Copy, Debug)]
pub struct SingleTimes {
    /// The handshake.
    pub handshake: RestartTimes,
    /// The whole call, at most.
    pub overall: Duration,
}

impl Default for SingleTimes {
    fn default() -> Self {
        Self {
            handshake: RestartTimes {
                call: Duration::from_secs(2),
                stop: Duration::from_secs(5),
                start: Duration::from_secs(5),
            },
            overall: Duration::from_secs(90),
        }
    }
}

/// The connection (nothing is ended here, so `taken_over` is always `None`).
pub struct Single<C> {
    /// The connection to the server that fits.
    pub connection: Connection<C>,
    /// Always `None` on this system.
    pub taken_over: Option<TakenOver>,
}

/// The connection to the server of this program that fits `expected`; starts one through `starter` if none runs. A silent server is
/// reported as `unsupported`. `exe` is not used here.
///
/// # Errors
/// [`SingleError`].
pub async fn ensure_single<C: FromClientHook>(
    socket: &Path,
    expected: &Expected,
    starter: &dyn ServerStarter,
    times: &SingleTimes,
    exe: Option<&Path>,
) -> Result<Single<C>, SingleError> {
    ensure_single_with(
        socket,
        expected,
        starter,
        times,
        exe,
        &SingleOptions::default(),
    )
    .await
}

/// [`ensure_single`] with options; nothing is ended here, so `unsupported` is never a question and `options` change nothing.
///
/// # Errors
/// [`SingleError`].
pub async fn ensure_single_with<C: FromClientHook>(
    socket: &Path,
    expected: &Expected,
    starter: &dyn ServerStarter,
    times: &SingleTimes,
    _exe: Option<&Path>,
    _options: &SingleOptions,
) -> Result<Single<C>, SingleError> {
    let work = async {
        // One start at a time: whoever comes second waits here, then finds the server the first one started. A lock that cannot be
        // taken for any reason but waiting (not this user's, refused by the system) fails the call; it never goes on without it.
        let _start = start_lock(socket).await?;
        Ok(connect_matching_with::<C>(socket, expected, starter, times.handshake).await)
    };
    match tokio::time::timeout(times.overall, work).await {
        Ok(Ok(Ok(connection))) => Ok(Single {
            connection,
            taken_over: None,
        }),
        Ok(Ok(Err(e))) if error::is_silent(&e) => Err(SingleError::Unresponsive(Stuck::new(
            "unsupported",
            times.overall,
        ))),
        Ok(Ok(Err(e))) => Err(SingleError::Handshake(e)),
        Ok(Err(e)) => Err(e),
        Err(_) => Err(SingleError::TooLong(times.overall)),
    }
}

/// The start lock of the program that listens on `socket`, for the user of this process.
async fn start_lock(socket: &Path) -> Result<mutex::Held, SingleError> {
    let io = |e: io::Error| SingleError::Handshake(HandshakeError::Io(e));
    let owner = Owner::of_this_process()
        .ok_or_else(|| io(io::Error::other("the user of this process is not known")))?;
    take(&NamedMutex, &SessionName::of(&owner, socket))
        .await
        .map_err(io)
}
