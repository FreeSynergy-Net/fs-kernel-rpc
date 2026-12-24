//! The heartbeat of a service together with its ticker: the one value a service holds to be found alive.
//!
//! Pattern: RAII + Active object (the ticker as the companion of the [`Heartbeat`]) - holds the sign of life of a service and ticks it
//! from the loop that serves. Deviation: the thread that answers is the [`Heartbeat`]'s own; only the ticker lives on the serving loop.

use crate::way::Reach;
use std::io;
use std::rc::Rc;
use std::time::Duration;

use super::Heartbeat;

/// How often the serving loop says "I am not stuck".
pub(super) const EVERY: Duration = Duration::from_secs(1);

/// A [`Heartbeat`] that is ticked every second by the loop that serves (a task on the `LocalSet`), so a loop that stands still is
/// told apart from a healthy one: the thread that answers keeps answering, but the age of the last tick grows. Dropping it
/// stops the ticker and ends the heartbeat (the `.beat` socket or pipe goes).
///
/// Services get it by `Serving::with_heartbeat`; a program without that template (a window loop) starts it itself.
///
/// Must run on a `tokio::task::LocalSet` (it spawns the ticker with `spawn_local`; elsewhere that panics). Inside
/// `run_until_signal*` that is always the case. Works the same on Unix and Windows; a system with neither answers `Unsupported`.
pub struct Beating {
    beat: Rc<Heartbeat>,
    ticker: tokio::task::JoinHandle<()>,
}

impl Beating {
    /// Start the heartbeat next to `socket` (the socket the service binds) and its ticker.
    ///
    /// # Errors
    /// As for [`Heartbeat::start`]: another heartbeat answers there (`AddrInUse`), or the system has no heartbeat (`Unsupported`).
    ///
    /// # Panics
    /// Not called on a `LocalSet`.
    pub fn start(socket: &Reach) -> io::Result<Self> {
        let beat = Rc::new(Heartbeat::start(socket)?);
        let tick = Rc::clone(&beat);
        let ticker = tokio::task::spawn_local(async move {
            let mut every = tokio::time::interval(EVERY);
            loop {
                every.tick().await;
                tick.tick();
            }
        });
        Ok(Self { beat, ticker })
    }

    /// The heartbeat itself, for `busy`, `idle` and `on_save`.
    #[must_use]
    pub fn heart(&self) -> &Heartbeat {
        &self.beat
    }
}

impl Drop for Beating {
    fn drop(&mut self) {
        self.ticker.abort();
    }
}
