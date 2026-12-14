//! The shared change feed.

mod typed_support;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use capnp_rpc::new_client;
use fs_kernel_interfaces::common_capnp::change_listener;
use fs_objects::ObjectId;
use fs_rpc::FEED_ENDED_PROBLEM_TYPE;
use fs_rpc::{FEED_CAPACITY, Notice, change_channel, forward};

/// Counts changes; can fail on one of them, or never answer at all.
#[derive(Clone, Default)]
struct Listener {
    seen: Rc<Cell<usize>>,
    ended: Rc<RefCell<Option<String>>>,
    fail_at: Option<usize>,
    stall: bool,
}

impl change_listener::Server for Listener {
    async fn change(self: Rc<Self>, _: change_listener::ChangeParams) -> Result<(), capnp::Error> {
        self.seen.set(self.seen.get() + 1);
        if self.stall {
            std::future::pending::<()>().await;
        }
        if self.fail_at == Some(self.seen.get()) {
            return Err(capnp::Error::failed("listener broke".into()));
        }
        Ok(())
    }

    #[allow(clippy::unused_async_trait_impl)] // the generated server trait is async; nothing to await here
    async fn ended(
        self: Rc<Self>,
        params: change_listener::EndedParams,
        _: change_listener::EndedResults,
    ) -> Result<(), capnp::Error> {
        let problem = params.get()?.get_problem()?;
        assert_eq!(problem.get_type()?.to_str()?, FEED_ENDED_PROBLEM_TYPE);
        *self.ended.borrow_mut() = Some(problem.get_detail()?.to_string()?);
        Ok(())
    }
}

/// Waits for the CONDITION, not for a time: polls until it holds, fails with a clear message at the deadline.
async fn until(what: &str, condition: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !condition() {
        assert!(
            Instant::now() < deadline,
            "gave up after 10 s waiting for: {what}"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

async fn deleted(_: u32) -> Result<Option<Notice>, String> {
    Ok(Some(Notice::Deleted(ObjectId::new())))
}

async fn local<F: Future<Output = ()>>(test: F) {
    tokio::task::LocalSet::new().run_until(test).await;
}

#[tokio::test(flavor = "current_thread")]
async fn every_event_arrives_and_a_skipped_one_does_not() {
    local(async {
        let listener = Listener::default();
        let client: change_listener::Client = new_client(listener.clone());
        let (tx, rx) = change_channel();
        let _subscription = forward(rx, (), client, |n: u32| async move {
            Ok((n != 1).then(|| Notice::Deleted(ObjectId::new())))
        });
        for n in 0..3 {
            tx.send(n);
        }
        until("two changes seen", || listener.seen.get() >= 2).await;
        // A deliberate negative check: settle briefly, then the skipped event must still not have arrived.
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(listener.seen.get(), 2, "the skipped event was delivered");
    })
    .await;
}

#[tokio::test(flavor = "current_thread")]
async fn dropping_the_capability_ends_it_and_frees_the_program_side() {
    local(async {
        let guard = Arc::new(());
        let client: change_listener::Client = new_client(Listener::default());
        let (tx, rx) = change_channel();
        let subscription = forward(rx, guard.clone(), client, deleted);
        tx.send(1);
        until("the feed holds the program side", || {
            Arc::strong_count(&guard) == 2
        })
        .await;
        drop(subscription);
        until("the program side is freed", || {
            Arc::strong_count(&guard) == 1
        })
        .await;
    })
    .await;
}

#[tokio::test(flavor = "current_thread")]
async fn a_failing_listener_frees_the_program_side_while_the_capability_lives() {
    local(async {
        let guard = Arc::new(());
        let listener = Listener {
            fail_at: Some(1),
            ..Listener::default()
        };
        let client: change_listener::Client = new_client(listener);
        let (tx, rx) = change_channel();
        let _subscription = forward(rx, guard.clone(), client, deleted);
        for n in 0..4 {
            tx.send(n);
            tokio::task::yield_now().await;
        }
        until("the program side is freed", || {
            Arc::strong_count(&guard) == 1
        })
        .await;
    })
    .await;
}

#[tokio::test(flavor = "current_thread")]
async fn a_consumer_that_stops_answering_is_told_and_cannot_grow_memory() {
    local(async {
        let guard = Arc::new(());
        let listener = Listener {
            stall: true,
            ..Listener::default()
        };
        let client: change_listener::Client = new_client(listener.clone());
        let (tx, rx) = change_channel();
        let _subscription = forward(rx, guard.clone(), client, deleted);
        for n in 0..=u32::try_from(FEED_CAPACITY * 4).unwrap() {
            tx.send(n);
            if n % 1024 == 0 {
                tokio::task::yield_now().await;
            }
        }
        until("the stalled feed ends", || {
            Arc::strong_count(&guard) == 1 && listener.ended.borrow().is_some()
        })
        .await;
        assert_eq!(Arc::strong_count(&guard), 1, "the feed must have ended");
        assert!(
            listener
                .ended
                .borrow()
                .as_deref()
                .unwrap()
                .contains("behind")
        );
    })
    .await;
}

#[tokio::test(flavor = "current_thread")]
async fn a_burst_on_the_delivering_thread_reaches_a_healthy_consumer() {
    local(async {
        let listener = Listener::default();
        let client: change_listener::Client = new_client(listener.clone());
        let (tx, rx) = change_channel();
        let _subscription = forward(rx, (), client, deleted);
        let burst = u32::try_from(FEED_CAPACITY).unwrap();
        for n in 0..burst {
            tx.send(n);
        }
        until("the whole burst is seen", || {
            listener.seen.get() == FEED_CAPACITY
        })
        .await;
        assert_eq!(*listener.ended.borrow(), None);
        tx.send(0);
        until("the feed goes on", || {
            listener.seen.get() == FEED_CAPACITY + 1
        })
        .await;
    })
    .await;
}

#[tokio::test(flavor = "current_thread")]
async fn an_overflow_still_delivers_what_is_queued_and_then_says_so() {
    local(async {
        let listener = Listener::default();
        let client: change_listener::Client = new_client(listener.clone());
        let (tx, rx) = change_channel();
        let _subscription = forward(rx, (), client, deleted);
        for n in 0..=u32::try_from(FEED_CAPACITY).unwrap() {
            tx.send(n);
        }
        until("the overflow is told", || listener.ended.borrow().is_some()).await;
        assert_eq!(listener.seen.get(), FEED_CAPACITY);
        assert!(
            listener
                .ended
                .borrow()
                .as_deref()
                .unwrap()
                .contains("behind")
        );
    })
    .await;
}

#[tokio::test(flavor = "current_thread")]
async fn a_source_that_closes_is_told_too() {
    local(async {
        let listener = Listener::default();
        let client: change_listener::Client = new_client(listener.clone());
        let (tx, rx) = change_channel::<u32>();
        let _subscription = forward(rx, (), client, deleted);
        drop(tx);
        until("the close is told", || listener.ended.borrow().is_some()).await;
        assert!(
            listener
                .ended
                .borrow()
                .as_deref()
                .unwrap()
                .contains("closed")
        );
    })
    .await;
}

#[tokio::test(flavor = "current_thread")]
async fn a_change_that_cannot_be_told_ends_the_feed_and_says_so() {
    local(async {
        let listener = Listener::default();
        let client: change_listener::Client = new_client(listener.clone());
        let (tx, rx) = change_channel();
        let _subscription = forward(rx, (), client, |_: u32| async {
            Err::<Option<Notice>, _>("store is gone".to_string())
        });
        tx.send(1);
        until("the end is told", || listener.ended.borrow().is_some()).await;
        assert_eq!(listener.seen.get(), 0);
        assert!(
            listener
                .ended
                .borrow()
                .as_deref()
                .unwrap()
                .contains("store is gone")
        );
    })
    .await;
}
