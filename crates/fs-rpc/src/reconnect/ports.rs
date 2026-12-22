//! What the reconnect loop waits with: a timer and a monotonic clock, both handed in.
//!
//! Pattern: Strategy (two small seams, §7a.8: the loop never reads time or waits on its own, so a test or a platform without
//! tokio time chooses both). [`ReconnectPorts::system`] is the ONE place that makes the real ones.

use std::sync::Arc;
use std::time::Duration;

use fs_kernel_types::{Monotonic, SystemMonotonic};
use futures::future::LocalBoxFuture;

/// Waits for a span: the timer port of the door (A1 M12).
pub trait Timer: Send + Sync {
    /// A future that resolves after `span`.
    fn sleep(&self, span: Duration) -> LocalBoxFuture<'static, ()>;
}

/// The timer of the tokio runtime the door runs on.
#[derive(Clone, Copy, Debug, Default)]
pub struct TokioTimer;

impl Timer for TokioTimer {
    fn sleep(&self, span: Duration) -> LocalBoxFuture<'static, ()> {
        Box::pin(tokio::time::sleep(span))
    }
}

/// The time seams of [`keep_connected`](super::keep_connected).
#[derive(Clone)]
pub struct ReconnectPorts {
    /// How the loop waits (pauses, pings, the limit of one try).
    pub timer: Arc<dyn Timer>,
    /// How the loop measures the time since it began (the give-up limit).
    pub monotonic: Arc<dyn Monotonic>,
}

impl ReconnectPorts {
    /// The real timer and a monotonic clock started now.
    #[must_use]
    pub fn system() -> Self {
        Self {
            timer: Arc::new(TokioTimer),
            monotonic: Arc::new(SystemMonotonic::start()),
        }
    }
}

/// The times and the time seams of one reconnect loop, handed to [`keep_connected`](super::keep_connected) as one value.
#[derive(Clone)]
pub struct ReconnectPlan {
    /// The waits and limits.
    pub times: super::ReconnectTimes,
    /// How the loop waits and measures them.
    pub ports: ReconnectPorts,
}

impl ReconnectPlan {
    /// `times` with the real timer and clock.
    #[must_use]
    pub fn new(times: super::ReconnectTimes) -> Self {
        Self {
            times,
            ports: ReconnectPorts::system(),
        }
    }
}
