//! Ending a serving from inside, the way a signal does. Pattern: Observer (a value the owner of the serving holds: whoever has
//! a clone may ask, [`run_until_signal_serving`](super::run_until_signal_serving) waits on it next to the signals of the system).
//!
//! A program that decides to stop (a lease that ran out) must not send itself a signal: Windows has none to send. The request
//! belongs to one [`Serving`](super::Serving) and to no other one in the same process.

use std::sync::Arc;

use tokio::sync::watch;

/// Pattern: Observer - the stop of one serving. A clone is the same stop; a new one is independent of every other.
#[derive(Clone, Debug, Default)]
pub struct Stop(Arc<watch::Sender<bool>>);

impl Stop {
    /// A stop nobody has asked for yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Asks the serving that holds this stop to end in order, as a signal would. Callable from any thread, at any time (also
    /// before the server runs: the request is remembered until that run ends).
    pub fn request(&self) {
        self.0.send_replace(true);
    }

    /// Resolves once [`request`](Self::request) was called; every waiter hears it.
    pub async fn requested(&self) {
        // The sender lives in `self`, so the wait cannot end for another reason.
        let _ = self.0.subscribe().wait_for(|asked| *asked).await;
    }

    /// A run of the server. When the returned value is dropped (also after an error), a request that was made is forgotten:
    /// it belonged to this run.
    pub(super) fn run(&self) -> Run {
        Run(self.clone())
    }
}

/// Pattern: RAII guard - one run of the server on a [`Stop`].
pub(super) struct Run(Stop);

impl Drop for Run {
    fn drop(&mut self) {
        self.0.0.send_replace(false);
    }
}
