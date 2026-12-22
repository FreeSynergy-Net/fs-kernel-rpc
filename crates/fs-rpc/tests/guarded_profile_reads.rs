//! `Guarded`, step (2b) for READS and for the context: `page`, `changes` and `watch` are steps too (M11); the profile of a run sits
//! in the `Context` the module sees, before and after `introduce` (M12).
//!
//! Pattern: Test (in-process, a fake `Permits`). One step per read call; a run gets no `watch` (`guarded_watch.rs`).
#![allow(clippy::field_reassign_with_default, clippy::similar_names)]

mod guarded_profile_support;
mod guarded_support;
mod reach_support;
mod typed_support;

use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::object::ProfileRef;
use guarded_profile_support::{guarded, permit, plain, profile, seat};
use guarded_support::CREATE;
use guarded_support::client::{introduce, invoke, page_err, run, watch_in};

async fn changes_err(c: &form_source::Client) -> bool {
    c.changes_request().send().promise.await.is_err()
}

/// Which of page / changes / watch were REFUSED on `c`.
async fn refused(c: &form_source::Client) -> [bool; 3] {
    [
        page_err(c).await,
        changes_err(c).await,
        watch_in(c, "").await.2.is_err(),
    ]
}

/// A bot without a profile reads nothing: no page, no changes, no watch.
#[test]
fn a_bot_without_a_profile_cannot_read() {
    run(async {
        let (g, _) = guarded(&[("reader", permit(&["form.read", "change.watch"], 10))]);
        assert_eq!(refused(&plain(&g, "runalice")).await, [true; 3]);
    });
}

/// A run whose permit lists no `form.read` cannot read; with it it can. `watch` is refused to a run whatever it lists.
#[test]
fn a_run_reads_only_with_form_read_in_its_permit_and_never_watches() {
    run(async {
        let (g, _) = guarded(&[
            ("writer", permit(&[CREATE], 10)),
            ("reader", permit(&["form.read", "change.watch"], 10)),
        ]);
        assert_eq!(refused(&seat(&g, "runalice", "writer")).await, [true; 3]);
        assert_eq!(
            refused(&seat(&g, "runalice", "reader")).await,
            [false, false, true]
        );
    });
}

/// A person without a profile reads as before.
#[test]
fn a_person_without_a_profile_reads_unchanged() {
    run(async {
        let (g, _) = guarded(&[]);
        assert_eq!(refused(&plain(&g, "alice")).await, [false; 3]);
    });
}

/// One step per read call (budget 2 = two pages).
#[test]
fn a_read_costs_one_step() {
    run(async {
        let (g, _) = guarded(&[("reader", permit(&["form.read"], 2))]);
        let c = seat(&g, "runalice", "reader");
        assert!(!page_err(&c).await, "the first step");
        assert!(!page_err(&c).await, "the second step");
        assert!(page_err(&c).await, "the third is over the budget");
    });
}

/// M12:
#[test]
fn the_module_sees_the_profile_of_the_run_before_and_after_introduce() {
    run(async {
        let (g, _) = guarded(&[("writer", permit(&[CREATE], 10))]);
        let (run_seat, person) = (seat(&g, "runalice", "writer"), plain(&g, "alice"));
        for _ in 0..2 {
            for c in [&run_seat, &person] {
                let w = invoke(c, CREATE, "", &[("text", "x")]).await;
                assert!(!w.failed, "{w:?}");
            }
            introduce(&run_seat, "org.example.Prog", "1").await;
            introduce(&person, "org.example.Prog", "1").await;
        }
        let seen: Vec<Option<ProfileRef>> = g
            .core()
            .applied
            .borrow()
            .iter()
            .map(|cx| cx.run().cloned())
            .collect();
        let w = Some(profile("writer"));
        assert_eq!(seen, [w.clone(), None, w, None]);
        // introduce replaced `claimed` and nothing else.
        assert_eq!(
            g.core().applied.borrow()[2].claimed().program,
            "org.example.Prog"
        );
    });
}
