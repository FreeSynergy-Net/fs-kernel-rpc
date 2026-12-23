//! The request to stop this program (Ctrl-C, SIGTERM, a closed console), as a port.
//!
//! Pattern: Strategy ([`StopSignal`], one per system) + Null Object ([`NoStopSignal`]).

use std::io;

use futures::future::LocalBoxFuture;

/// Pattern: Strategy - how this system asks a program to end.
pub trait StopSignal {
    /// Registers the handlers NOW and answers a future that resolves when the stop is asked; a request that comes before the future
    /// is polled is remembered (a stop while the program opens its store must reach the clean shutdown, not kill the process).
    ///
    /// # Errors
    /// The handlers could not be registered, or the system has none (`Unsupported`).
    fn register(&self) -> io::Result<LocalBoxFuture<'static, ()>>;
}

/// Pattern: Null Object - a system that has no stop request: registering says `Unsupported`.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoStopSignal;

impl StopSignal for NoStopSignal {
    fn register(&self) -> io::Result<LocalBoxFuture<'static, ()>> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "this system has no stop request",
        ))
    }
}
