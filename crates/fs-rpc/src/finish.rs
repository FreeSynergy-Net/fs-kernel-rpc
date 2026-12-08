//! Writes that finish, whatever the client does.
//!
//! `capnp-rpc` drops a method's future when the client drops the call or the connection, so a write of
//! several steps could stop halfway without anyone being told. Such a method reads its parameters,
//! then hands the work to [`Underway::run_to_end`]: it runs on its own task, and a panic in it answers an error
//! instead of ending the connection with all its capabilities.
//!
//! The same holds when the program stops: dropping the `LocalSet` would cancel that task too. So the
//! tasks are tracked in the [`Underway`] of their door (several doors on one thread do not share one) and
//! [`Underway::finish`] waits for them. While it waits no new work begins: a client that sends more is
//! told the server is going away, instead of a write that the end of the wait could cut in half.
//!
//! Pattern: Command (detached execution) + Registry (the work under way of one door).

use std::future::Future;
use std::io;
use std::time::Duration;

use tokio_util::task::TaskTracker;

use super::problem::failed;

/// How long `run_until_signal` waits for work under way after a signal. Below the 90 s after which
/// systemd kills a service by default, so the program can still say what did not finish.
pub const FINISH_TIMEOUT: Duration = Duration::from_secs(30);

/// Pattern: Registry - the work under way of ONE door. A clone is the same registry.
///
/// Whoever ends the door waits on the SAME value the module hands its writes to. A service takes it from its
/// [`Serving`](super::Serving) (`serving.underway.clone()`) and never makes its own: nobody would wait for a new one.
/// A program that holds a module without a serving makes one, gives it to the module and calls [`finish`](Self::finish)
/// before it drops the `LocalSet`.
#[derive(Clone, Debug, Default)]
pub struct Underway(TaskTracker);

impl Underway {
    /// A registry with nothing under way.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Run `work` on its own local task to its end, even if the caller goes away.
    ///
    /// # Errors
    /// `work` panicked, or the door is stopping and `work` did not begin (kind `disconnected`).
    pub async fn run_to_end<T: 'static>(
        &self,
        work: impl Future<Output = T> + 'static,
    ) -> capnp::Result<T> {
        let task = (!self.0.is_closed()).then(|| self.0.spawn_local(work));
        let task =
            task.ok_or_else(|| capnp::Error::disconnected("the server is stopping".into()))?;
        task.await
            .map_err(|e| failed(format!("the operation did not finish: {e}")))
    }

    /// Wait up to `limit` for all [`run_to_end`](Self::run_to_end) work of this registry. Refuses new work meanwhile.
    ///
    /// # Errors
    /// `TimedOut`, naming how many did not finish: they end when the `LocalSet` is dropped.
    pub async fn finish(&self, limit: Duration) -> io::Result<()> {
        self.0.close();
        let waited = tokio::time::timeout(limit, self.0.wait()).await;
        let left = self.0.len();
        self.0.reopen();
        waited.map_err(|_| {
            io::Error::new(
                io::ErrorKind::TimedOut,
                format!("{left} writes did not finish within {limit:?}"),
            )
        })
    }
}
