//! `ensure_single` where there is no `/proc` and no heartbeat socket (Windows): the handshake; a server that holds the socket and
//! does not answer is, on Windows, ended through the process handle of the pipe's other end if it is a process of this user running
//! the program file `exe` (no save before the end: there is no heartbeat channel); otherwise it is reported (`server-unresponsive`,
//! `why` = `foreign-user`, `other-program`, `itself`, `not-ending`, or `unsupported` where nothing can be looked at).
//!
//! Pattern: Null object — the same names as the Unix `single` module, so a program compiles everywhere. The types of the error are the
//! Unix ones (`error.rs`, shared by path); only the limits are fewer.

#[path = "single/ask.rs"]
mod ask;
#[cfg(test)]
#[path = "single/ask_tests.rs"]
mod ask_tests;
#[path = "single/error.rs"]
mod error;
#[path = "single/stuck.rs"]
mod stuck;
#[cfg(test)]
#[path = "single/stuck_tests.rs"]
mod stuck_tests;

use crate::way::Reach;
use std::path::Path;
use std::time::Duration;

use capnp::capability::FromClientHook;

pub use ask::{AskPolicy, SingleOptions, has_surface, surface_from};
pub use error::{CHOICE_TOKENS, Choices, SingleError, Stuck, TakenOver, WHY_TOKENS};

use crate::{Connection, Expected, RestartTimes, ServerStarter, connect_matching_with};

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
    socket: &Reach,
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
    socket: &Reach,
    expected: &Expected,
    starter: &dyn ServerStarter,
    times: &SingleTimes,
    exe: Option<&Path>,
    _options: &SingleOptions,
) -> Result<Single<C>, SingleError> {
    let work = connect_matching_with::<C>(socket, expected, starter, times.handshake);
    match tokio::time::timeout(times.overall, work).await {
        Ok(Ok(connection)) => Ok(Single {
            connection,
            taken_over: None,
        }),
        Ok(Err(e)) if error::is_silent(&e) => silent(socket, expected, starter, times, exe).await,
        Ok(Err(e)) => Err(SingleError::Handshake(e)),
        Err(_) => Err(SingleError::TooLong(times.overall)),
    }
}

/// The server holds the socket and does not answer. Nothing can end it here (no system call for it): reported.
#[cfg(not(windows))]
async fn silent<C: FromClientHook>(
    _socket: &Reach,
    _expected: &Expected,
    _starter: &dyn ServerStarter,
    times: &SingleTimes,
    _exe: Option<&Path>,
) -> Result<Single<C>, SingleError> {
    Err(SingleError::Unresponsive(Stuck::new(
        "unsupported",
        times.overall,
    )))
}

/// How long to wait between two looks while the ended server lets go of the pipe.
#[cfg(windows)]
const LOOK_AGAIN: Duration = Duration::from_millis(200);

/// The server holds the socket and does not answer: if it is this user's process running `exe`, end it (through the handle of
/// the pipe's other end, see `Instances` of the Windows way) and connect again, starting a new one.
#[cfg(windows)]
async fn silent<C: FromClientHook>(
    socket: &Reach,
    expected: &Expected,
    starter: &dyn ServerStarter,
    times: &SingleTimes,
    exe: Option<&Path>,
) -> Result<Single<C>, SingleError> {
    use fs_kernel_way::{EndRefused, ExpectedProgram};

    let Some(exe) = exe else {
        return Err(SingleError::Unresponsive(Stuck::new(
            "unsupported",
            times.overall,
        )));
    };
    // The server of the pipe, held by the handle of the pipe's other end: its owner and program file are checked and it is ended
    // through that handle (no number is looked up).
    let not_ending = || SingleError::Unresponsive(Stuck::new("not-ending", times.overall));
    let Ok(Some(instance)) = socket.way().instances().find(socket.address()).await else {
        return Err(not_ending());
    };
    if let Err(refused) = instance.end(&ExpectedProgram::ProgramFile(exe.to_owned())) {
        let why = match refused {
            EndRefused::OtherUser => "foreign-user",
            EndRefused::OtherProgram => "other-program",
            EndRefused::ThisProcess => "itself",
            _ => "not-ending",
        };
        return Err(SingleError::Unresponsive(Stuck::new(why, times.overall)));
    }
    let began = std::time::Instant::now();
    loop {
        let work = connect_matching_with::<C>(socket, expected, starter, times.handshake);
        match tokio::time::timeout(times.handshake.start.max(times.handshake.call), work).await {
            Ok(Ok(connection)) => {
                return Ok(Single {
                    connection,
                    taken_over: Some(TakenOver {
                        pid: instance.number_for_report().unwrap_or(0),
                        saved: crate::Saved::Nothing,
                        how: "terminate",
                    }),
                });
            }
            _ if began.elapsed() < times.handshake.stop => tokio::time::sleep(LOOK_AGAIN).await,
            Ok(Err(e)) => return Err(SingleError::Handshake(e)),
            Err(_) => return Err(SingleError::TooLong(times.overall)),
        }
    }
}
