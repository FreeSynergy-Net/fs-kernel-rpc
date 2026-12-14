//! Writes that finish whatever the client does.

mod typed_support;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use fs_rpc::Underway;

#[tokio::test(flavor = "current_thread")]
async fn work_goes_on_when_the_caller_is_dropped() {
    tokio::task::LocalSet::new()
        .run_until(async {
            let steps = Rc::new(Cell::new(0));
            let seen = steps.clone();
            let door = Underway::new();
            let call = door.run_to_end(async move {
                for _ in 0..3 {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                    seen.set(seen.get() + 1);
                }
            });
            let _ = tokio::time::timeout(Duration::from_millis(30), call).await;
            assert!(steps.get() < 3, "the test must drop the call midway");
            tokio::time::sleep(Duration::from_millis(100)).await;
            assert_eq!(steps.get(), 3);
        })
        .await;
}

#[tokio::test(flavor = "current_thread")]
async fn a_panic_answers_an_error() {
    tokio::task::LocalSet::new()
        .run_until(async {
            let answer = Underway::new()
                .run_to_end(async {
                    panic!("boom");
                })
                .await;
            assert!(answer.is_err());
        })
        .await;
}

#[tokio::test(flavor = "current_thread")]
async fn the_wait_for_work_under_way_has_an_end_and_says_so() {
    tokio::task::LocalSet::new()
        .run_until(async {
            let door = Underway::new();
            let stuck = door.run_to_end(std::future::pending::<()>());
            let _ = tokio::time::timeout(Duration::from_millis(10), stuck).await;
            let left = door.finish(Duration::from_millis(20)).await.unwrap_err();
            assert_eq!(left.kind(), std::io::ErrorKind::TimedOut);
            assert!(left.to_string().contains("1 writes"), "{left}");
            assert!(
                door.run_to_end(async {}).await.is_ok(),
                "new work after the wait"
            );
        })
        .await;
}

#[tokio::test(flavor = "current_thread")]
async fn nothing_under_way_means_no_wait_at_all() {
    tokio::task::LocalSet::new()
        .run_until(async {
            Underway::new().finish(Duration::ZERO).await.unwrap();
        })
        .await;
}

/// Two doors on one thread: ending one neither waits for the writes of the other nor refuses them.
#[tokio::test(flavor = "current_thread")]
async fn a_door_that_stops_leaves_the_other_door_of_the_thread_alone() {
    tokio::task::LocalSet::new()
        .run_until(async {
            let (one, other) = (Underway::new(), Underway::new());
            let stuck = other.run_to_end(std::future::pending::<()>());
            let _ = tokio::time::timeout(Duration::from_millis(10), stuck).await;
            one.finish(Duration::ZERO).await.unwrap();
            let busy = other.clone();
            let waiting =
                tokio::task::spawn_local(
                    async move { busy.finish(Duration::from_millis(100)).await },
                );
            tokio::task::yield_now().await;
            assert!(one.run_to_end(async {}).await.is_ok());
            assert!(other.run_to_end(async {}).await.is_err());
            assert!(waiting.await.unwrap().is_err());
        })
        .await;
}
