//! Tests of `feed.rs` when something fails: the module cannot describe a change, or the break sink panics.
//!
//! Pattern: Test Stub (`FailsOnce`, the broken break sink).

use std::cell::Cell;

use super::*;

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
