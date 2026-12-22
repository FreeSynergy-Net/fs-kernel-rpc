//! The rows of a neighbour that is late, restarts, waits for "me" or hangs.
//!
//! Pattern: Test double (a neighbour on a real socket, served and stopped by the row).

use std::cell::RefCell;
use std::time::Instant;

use fs_kernel_interfaces::object::Dispatch;
use fs_kernel_interfaces::owner::OwnerProblem;

use super::test_shelf::{OFFER, Served, door};
use super::test_support::{LIST, linked_to, name, query, run, socket, tree_of};
use crate::NotSetUpYet;
use crate::typed_support::kind;

#[test]
fn a_neighbour_that_is_not_there_is_asked_again_later_and_after_a_restart() {
    let (_dir, path) = socket();
    run(async {
        let (router, _) = linked_to(&path, LIST);
        assert_eq!(tree_of(&router).await, Err("unavailable".to_owned()));
        let neighbour = Served::at(&path, || door(true));
        assert!(tree_of(&router).await.is_ok(), "started later");
        neighbour.stop();
        assert_eq!(tree_of(&router).await, Err("unavailable".to_owned()));
        let neighbour = Served::at(&path, || door(true));
        assert!(tree_of(&router).await.is_ok(), "started again");
        neighbour.stop();
        // Restarted between two asks: the held connection is dead, the same ask dials anew.
        let neighbour = Served::at(&path, || door(true));
        assert!(tree_of(&router).await.is_ok(), "restarted unnoticed");
        neighbour.stop();
    });
}

#[test]
fn a_neighbour_without_me_has_not_read_yet_and_answers_once_it_has() {
    let (_dir, path) = socket();
    let (found, me) = tokio::sync::oneshot::channel::<()>();
    let neighbour = Served::at(&path, move || {
        let late = NotSetUpYet::new(name("catalog"));
        late.told(OwnerProblem::NoMe {
            hint: "start".into(),
        });
        let handed = late.clone();
        tokio::task::spawn_local(async move {
            if me.await.is_ok() {
                handed.hand_over(door(true));
            }
        });
        late
    });
    run(async {
        let (router, _) = linked_to(&path, LIST);
        assert_eq!(tree_of(&router).await, Err("not-ready".to_owned()));
        let page = router.page(&kind(OFFER), query()).await.expect("a notice");
        assert!(page.records.is_empty() && page.notice.is_some());
        found.send(()).expect("the neighbour listens");
        for _ in 0..200 {
            if tree_of(&router).await.is_ok() {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("the handed over neighbour is not read");
    });
    neighbour.stop();
}

#[test]
fn a_neighbour_that_hangs_costs_the_limit_and_holds_nobody_else() {
    let (_dir, path) = socket();
    let (_other_dir, other) = socket();
    let healthy = Served::at(&other, || door(true));
    // Bound and never served: the dial is taken, no answer ever comes.
    let (release, held) = std::sync::mpsc::channel::<()>();
    let (bound, ready) = std::sync::mpsc::channel::<()>();
    let hung = path.clone();
    let thread = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        let _guard = runtime.enter();
        let _socket = runtime
            .block_on(crate::way::test_at(&hung).listen())
            .expect("bind");
        bound.send(()).expect("the test waits");
        let _ = held.recv();
    });
    ready.recv().expect("bound");
    run(async {
        let short = LIST.replace("5000", "300");
        let (slow, _) = linked_to(&path, &short);
        let (quick, _) = linked_to(&other, LIST);
        let started = Instant::now();
        let order = RefCell::new(Vec::new());
        let waiting = async {
            let answer = tree_of(&slow).await;
            order.borrow_mut().push("slow");
            answer
        };
        let meanwhile = async {
            let answer = tree_of(&quick).await;
            order.borrow_mut().push("quick");
            answer
        };
        let (hung, fine) = tokio::join!(waiting, meanwhile);
        assert_eq!(hung, Err("unavailable".to_owned()));
        assert!(fine.is_ok());
        assert_eq!(*order.borrow(), ["quick", "slow"]);
        assert!(started.elapsed().as_secs() < 5);
    });
    release.send(()).expect("the holder waits");
    thread.join().expect("ends");
    healthy.stop();
}
