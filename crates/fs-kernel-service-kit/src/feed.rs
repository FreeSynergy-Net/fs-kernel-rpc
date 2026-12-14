//! From the change stream of a store to the feed of the module: heads of units only, each with its scopes, and a loss told to the
//! wrapper instead of dropped.
//!
//! Pattern: Observer (the store broadcasts, the pump is the subscriber); second event `FeedLoss` like `onError` in Reactive Streams.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use fs_kernel_interfaces::module::{ChangeFeed, ChangeRef, FeedBreak, FeedLoss};
use fs_objects::Activity;
use tokio::sync::broadcast::{Receiver, error::RecvError};
use tokio::task::JoinHandle;

use crate::change::{Seen, change_ref};

/// Pattern: Strategy – what only the module knows about a log entry: the record it is about and the scopes it belongs to.
#[allow(async_fn_in_trait)] // the feed runs in the `LocalSet` of the module, nothing here is `Send`
pub trait Describe: 'static {
    /// Why the module could not answer, for example a failed read of its store.
    type Error;

    /// The record the change is about.
    ///
    /// # Errors
    /// When the module cannot say it: answer the error, never an empty record. The change counts as lost.
    async fn seen(&self, a: &Activity) -> Result<Seen, Self::Error>;

    /// The scope ids the change belongs to.
    ///
    /// # Errors
    /// When the module cannot say them: answer the error, never a guessed or empty set. The change counts as lost.
    async fn scopes(&self, a: &Activity) -> Result<BTreeSet<String>, Self::Error>;
}

/// Where a loss goes. A pump that panics tells `Closed` while it unwinds, so it never just stops. A sink that panicked itself is not
/// told again, and the destructor lets no panic out: a panic there while unwinding would abort the whole module service.
struct Lost {
    sink: Option<Rc<FeedBreak>>,
    /// Set while the sink runs; it stays set if the sink panics.
    in_sink: Cell<bool>,
}

impl Lost {
    fn new(sink: Option<Rc<FeedBreak>>) -> Self {
        Self {
            sink,
            in_sink: Cell::new(false),
        }
    }

    fn tell(&self, loss: FeedLoss) {
        if let Some(sink) = &self.sink {
            self.in_sink.set(true);
            sink(loss);
            self.in_sink.set(false);
        }
    }
}

impl Drop for Lost {
    fn drop(&mut self) {
        if std::thread::panicking() && !self.in_sink.get() {
            // the panic of the sink is already reported by the panic hook; it must not leave the destructor
            let _ = catch_unwind(AssertUnwindSafe(|| self.tell(FeedLoss::Closed)));
        }
    }
}

/// The feeds of one module: what `ModuleRead::feed` and `ModuleRead::on_feed_break` need. Dropping it ends the pumps.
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
    /// the pump ends. A `source` that could not be subscribed is `Closed` at once. A change that `describe` cannot answer is not handed
    /// on: it is told as `Lagged { missed: 1 }` and the pump goes on.
    ///
    /// # Panics
    /// Outside a `LocalSet`: the pump is a local task (`tokio::task::spawn_local`).
    pub fn follow<E>(
        &self,
        source: Result<Receiver<Activity>, E>,
        describe: impl Describe,
        sink: ChangeFeed,
    ) {
        let lost = Lost::new(self.broke.borrow().clone());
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

async fn described<D: Describe>(describe: &D, a: &Activity) -> Result<ChangeRef, D::Error> {
    let seen = describe.seen(a).await?;
    let scopes = describe.scopes(a).await?;
    Ok(change_ref(a, &seen).in_scopes(scopes))
}

async fn pump(mut rx: Receiver<Activity>, describe: impl Describe, sink: ChangeFeed, lost: Lost) {
    loop {
        match rx.recv().await {
            // the head of a unit only (its members are not changes of their own)
            Ok(a) if a.unit.is_none() => match described(&describe, &a).await {
                Ok(change) => sink(&change),
                Err(_) => lost.tell(FeedLoss::Lagged { missed: 1 }),
            },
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
