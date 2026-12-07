//! Tests of `feed.rs`: delivery, and every way a change can get lost is told.
//!
//! Pattern: Test Spy (`Log` records what reached the sink and what was told as lost).

use std::cell::Cell;
use std::future::ready;

use fs_interfaces::module::ChangeRef;
use fs_objects::ActivityId;
use tokio::sync::broadcast::channel;
use tokio::task::LocalSet;

use super::*;
use crate::test_support::{ID, activity};

struct Fixed;

impl Describe for Fixed {
    type Error = ();

    async fn seen(&self, a: &Activity) -> Result<Seen, ()> {
        let object = format!("card-{}", a.revision);
        ready(Ok(Seen {
            object,
            undoes: None,
        }))
        .await
    }

    async fn scopes(&self, _a: &Activity) -> Result<BTreeSet<String>, ()> {
        ready(Ok(BTreeSet::from(["board".to_owned()]))).await
    }
}

struct Panics;

impl Describe for Panics {
    type Error = ();

    async fn seen(&self, _a: &Activity) -> Result<Seen, ()> {
        ready(()).await;
        panic!("the module broke while describing")
    }

    async fn scopes(&self, _a: &Activity) -> Result<BTreeSet<String>, ()> {
        ready(Ok(BTreeSet::new())).await
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Question {
    Seen,
    Scopes,
}

/// Like `Fixed`, but the first time the one question is asked the read fails.
struct FailsOnce(Cell<Option<Question>>);

impl FailsOnce {
    fn read(&self, question: Question) -> Result<(), ()> {
        if self.0.get() == Some(question) {
            self.0.set(None);
            return Err(());
        }
        Ok(())
    }
}

impl Describe for FailsOnce {
    type Error = ();

    async fn seen(&self, a: &Activity) -> Result<Seen, ()> {
        self.read(Question::Seen)?;
        Fixed.seen(a).await
    }

    async fn scopes(&self, a: &Activity) -> Result<BTreeSet<String>, ()> {
        self.read(Question::Scopes)?;
        Fixed.scopes(a).await
    }
}

#[derive(Clone, Default)]
struct Log {
    changes: Rc<RefCell<Vec<ChangeRef>>>,
    losses: Rc<RefCell<Vec<FeedLoss>>>,
}

impl Log {
    fn feeds(&self) -> Feeds {
        let feeds = Feeds::default();
        let losses = self.losses.clone();
        feeds.on_break(Box::new(move |l| losses.borrow_mut().push(l)));
        feeds
    }

    fn sink(&self) -> ChangeFeed {
        let changes = self.changes.clone();
        Box::new(move |c| changes.borrow_mut().push(c.clone()))
    }

    fn objects(&self) -> Vec<String> {
        self.changes
            .borrow()
            .iter()
            .map(|c| c.object.clone())
            .collect()
    }

    fn losses(&self) -> Vec<FeedLoss> {
        self.losses.borrow().clone()
    }
}

async fn settle() {
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
}

type Source = Result<Receiver<Activity>, ()>;

#[tokio::test]
async fn heads_arrive_with_their_scopes_and_members_do_not() {
    LocalSet::new()
        .run_until(async {
            let (log, (tx, rx)) = (Log::default(), channel(8));
            let feeds = log.feeds();
            feeds.follow(Source::Ok(rx), Fixed, log.sink());
            let mut member = activity("Update", 2);
            member.unit = serde_json::from_value::<ActivityId>(ID.into()).ok();
            assert!(member.unit.is_some());
            for a in [activity("Create", 1), member, activity("Update", 3)] {
                tx.send(a).expect("listening");
            }
            settle().await;
            assert_eq!(log.objects(), ["card-1", "card-3"]);
            let scopes = BTreeSet::from(["board".to_owned()]);
            let first = change_ref(
                &activity("Create", 1),
                &Fixed.seen(&activity("Create", 1)).await.expect("fixed"),
            );
            assert_eq!(log.changes.borrow()[0], first.in_scopes(scopes));
            assert_eq!(log.losses(), []);
        })
        .await;
}

#[tokio::test]
async fn a_lagged_source_is_told_and_the_pump_goes_on() {
    LocalSet::new()
        .run_until(async {
            let (log, (tx, rx)) = (Log::default(), channel(1));
            let feeds = log.feeds();
            feeds.follow(Source::Ok(rx), Fixed, log.sink());
            for revision in 1..=3 {
                tx.send(activity("Update", revision)).expect("listening");
            }
            settle().await;
            assert_eq!(log.losses(), [FeedLoss::Lagged { missed: 2 }]);
            tx.send(activity("Update", 4)).expect("still listening");
            settle().await;
            assert_eq!(log.objects(), ["card-3", "card-4"]);
            assert_eq!(log.losses().len(), 1);
        })
        .await;
}

#[tokio::test]
async fn a_closed_source_delivers_what_is_queued_and_is_told_once() {
    LocalSet::new()
        .run_until(async {
            let (log, (tx, rx)) = (Log::default(), channel(8));
            let feeds = log.feeds();
            feeds.follow(Source::Ok(rx), Fixed, log.sink());
            tx.send(activity("Update", 1)).expect("listening");
            drop(tx);
            settle().await;
            assert_eq!(log.objects(), ["card-1"]);
            assert_eq!(log.losses(), [FeedLoss::Closed]);
            assert!(feeds.tasks.borrow()[0].is_finished());
        })
        .await;
}

#[tokio::test]
async fn a_source_that_cannot_be_subscribed_is_closed_at_once() {
    let log = Log::default();
    let feeds = log.feeds();
    feeds.follow(Source::Err(()), Fixed, log.sink());
    assert_eq!(log.losses(), [FeedLoss::Closed]);
    assert!(feeds.tasks.borrow().is_empty());
}

#[tokio::test]
async fn a_pump_that_panics_is_told_as_closed() {
    LocalSet::new()
        .run_until(async {
            let (log, (tx, rx)) = (Log::default(), channel(8));
            let feeds = log.feeds();
            feeds.follow(Source::Ok(rx), Panics, log.sink());
            tx.send(activity("Update", 1)).expect("listening");
            settle().await;
            assert_eq!(log.losses(), [FeedLoss::Closed]);
            assert_eq!(log.objects(), Vec::<String>::new());
        })
        .await;
}

#[tokio::test]
async fn dropping_the_feeds_ends_the_pump_without_a_loss() {
    LocalSet::new()
        .run_until(async {
            let (log, (tx, rx)) = (Log::default(), channel(8));
            let feeds = log.feeds();
            feeds.follow(Source::Ok(rx), Fixed, log.sink());
            settle().await;
            drop(feeds);
            settle().await;
            assert_eq!(tx.receiver_count(), 0);
            assert_eq!(log.losses(), []);
        })
        .await;
}

#[tokio::test]
async fn a_change_that_cannot_be_described_is_one_loss_and_the_pump_goes_on() {
    LocalSet::new()
        .run_until(async {
            for question in [Question::Seen, Question::Scopes] {
                let (log, (tx, rx)) = (Log::default(), channel(8));
                let feeds = log.feeds();
                let describe = FailsOnce(Cell::new(Some(question)));
                feeds.follow(Source::Ok(rx), describe, log.sink());
                tx.send(activity("Update", 1)).expect("listening");
                settle().await;
                assert_eq!(log.losses(), [FeedLoss::Lagged { missed: 1 }]);
                assert_eq!(log.objects(), Vec::<String>::new());
                tx.send(activity("Update", 2)).expect("still listening");
                settle().await;
                assert_eq!(log.objects(), ["card-2"]);
                assert_eq!(log.losses().len(), 1);
            }
        })
        .await;
}

/// Feeds whose break sink counts the call and then panics.
fn feeds_with_a_broken_sink() -> (Feeds, Rc<Cell<u32>>) {
    let (feeds, calls) = (Feeds::default(), Rc::new(Cell::new(0)));
    let count = calls.clone();
    feeds.on_break(Box::new(move |_| {
        count.set(count.get() + 1);
        panic!("the wrapper's sink broke")
    }));
    (feeds, calls)
}

#[tokio::test]
async fn a_break_sink_that_panics_is_not_told_again() {
    LocalSet::new()
        .run_until(async {
            let (feeds, calls) = feeds_with_a_broken_sink();
            let (tx, rx) = channel(8);
            feeds.follow(Source::Ok(rx), Fixed, Box::new(|_| {}));
            settle().await;
            drop(tx);
            settle().await;
            assert_eq!(calls.get(), 1);
            assert!(feeds.tasks.borrow()[0].is_finished());
        })
        .await;
}

#[tokio::test]
async fn a_break_sink_that_panics_while_the_pump_unwinds_stays_inside_the_destructor() {
    LocalSet::new()
        .run_until(async {
            let (feeds, calls) = feeds_with_a_broken_sink();
            let (tx, rx) = channel(8);
            feeds.follow(Source::Ok(rx), Panics, Box::new(|_| {}));
            tx.send(activity("Update", 1)).expect("listening");
            settle().await;
            assert_eq!(calls.get(), 1);
            assert!(feeds.tasks.borrow()[0].is_finished());
        })
        .await;
}
