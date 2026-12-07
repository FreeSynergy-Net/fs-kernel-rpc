//! From the change stream of a store to the feed of the module: heads of units only, each with its scopes, and a loss told to the
//! wrapper instead of dropped.
//!
//! Pattern: Observer (the store broadcasts, the pump is the subscriber); second event `FeedLoss` like `onError` in Reactive Streams.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use fs_interfaces::module::{ChangeFeed, FeedBreak, FeedLoss};
use fs_objects::Activity;
use tokio::sync::broadcast::{Receiver, error::RecvError};
use tokio::task::JoinHandle;

use crate::change::{Seen, change_ref};

/// Pattern: Strategy – what only the module knows about a log entry: the record it is about and the scopes it belongs to.
#[allow(async_fn_in_trait)] // the feed runs in the `LocalSet` of the module, nothing here is `Send`
pub trait Describe: 'static {
    /// The record the change is about.
    async fn seen(&self, a: &Activity) -> Seen;
    /// The scope ids the change belongs to.
    async fn scopes(&self, a: &Activity) -> BTreeSet<String>;
}

/// Where a loss goes. A pump that panics tells `Closed` while it unwinds, so it never just stops.
struct Lost(Option<Rc<FeedBreak>>);

impl Lost {
    fn tell(&self, loss: FeedLoss) {
        if let Some(sink) = &self.0 {
            sink(loss);
        }
    }
}

impl Drop for Lost {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.tell(FeedLoss::Closed);
        }
    }
}

/// The feeds of one module: what `ModuleCore::feed` and `ModuleCore::on_feed_break` need. Dropping it ends the pumps.
#[derive(Default)]
pub struct Feeds {
    broke: RefCell<Option<Rc<FeedBreak>>>,
    tasks: RefCell<Vec<JoinHandle<()>>>,
}

impl Feeds {
    /// Where losses of the feeds started AFTER this call are told (the contract: the wrapper registers before it asks for the feed).
    pub fn on_break(&self, sink: FeedBreak) {
        *self.broke.borrow_mut() = Some(Rc::new(sink));
    }

    /// Hand every head activity of `source` to `sink` as a `ChangeRef` with its scopes.
    ///
    /// `Lagged` is told and the pump goes on (the wrapper ends the subscriptions, a new one listens again); `Closed` is told once and
    /// the pump ends. A `source` that could not be subscribed is `Closed` at once.
    ///
    /// # Panics
    /// Outside a `LocalSet`: the pump is a local task (`tokio::task::spawn_local`).
    pub fn follow<E>(
        &self,
        source: Result<Receiver<Activity>, E>,
        describe: impl Describe,
        sink: ChangeFeed,
    ) {
        let lost = Lost(self.broke.borrow().clone());
        let Ok(rx) = source else {
            lost.tell(FeedLoss::Closed);
            return;
        };
        let task = tokio::task::spawn_local(pump(rx, describe, sink, lost));
        self.tasks.borrow_mut().push(task);
    }
}

impl Drop for Feeds {
    fn drop(&mut self) {
        for task in self.tasks.borrow().iter() {
            task.abort();
        }
    }
}

async fn pump(mut rx: Receiver<Activity>, describe: impl Describe, sink: ChangeFeed, lost: Lost) {
    loop {
        match rx.recv().await {
            // the head of a unit only (its members are not changes of their own)
            Ok(a) if a.unit.is_none() => {
                let change =
                    change_ref(&a, &describe.seen(&a).await).in_scopes(describe.scopes(&a).await);
                sink(&change);
            }
            Ok(_) => {}
            Err(RecvError::Lagged(n)) => lost.tell(FeedLoss::Lagged { missed: n }),
            Err(RecvError::Closed) => {
                lost.tell(FeedLoss::Closed);
                break;
            }
        }
    }
}

#[cfg(test)]
#[path = "feed_tests.rs"]
mod tests;
