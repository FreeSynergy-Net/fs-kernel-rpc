//! `Guarded`, step (2b) for READS and for the context: `page`, `changes` and `watch` are steps too (M11); the profile of a run sits
//! in the `Context` the module sees, before and after `introduce` (M12).
//!
//! Pattern: Test (in-process, a fake `Permits`). One step per read call; the events a `watch` pushes later are not counted.
#![allow(clippy::field_reassign_with_default, clippy::similar_names)]

mod guarded_profile_support;
mod guarded_support;

use fs_interfaces::formsource_capnp::form_source;
use fs_interfaces::object::ProfileRef;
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

/// A run whose permit lists neither `form.read` nor `change.watch` cannot read; with them it can.
#[test]
fn a_run_reads_only_with_form_read_and_change_watch_in_its_permit() {
    run(async {
        let (g, _) = guarded(&[
            ("writer", permit(&[CREATE], 10)),
            ("reader", permit(&["form.read", "change.watch"], 10)),
            ("page-only", permit(&["form.read"], 10)),
        ]);
        assert_eq!(refused(&seat(&g, "runalice", "writer")).await, [true; 3]);
        assert_eq!(refused(&seat(&g, "runalice", "reader")).await, [false; 3]);
        assert_eq!(
            refused(&seat(&g, "runalice", "page-only")).await,
            [false, false, true],
            "`change.watch` is its own key"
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

/// One step per read call; an event pushed to a watch afterwards costs nothing (budget 2 = the watch and one page).
#[test]
fn a_read_costs_one_step_and_pushed_events_cost_none() {
    run(async {
        let (g, _) = guarded(&[("reader", permit(&["form.read", "change.watch"], 2))]);
        let c = seat(&g, "runalice", "reader");
        let (seen, _, answer) = watch_in(&c, "").await;
        assert!(answer.is_ok());
        let made = invoke(&plain(&g, "alice"), CREATE, "", &[("text", "x")]).await;
        assert!(!made.failed, "{made:?}");
        guarded_support::client::wait_for(|| !seen.borrow().is_empty()).await;
        assert!(!page_err(&c).await, "the second step");
        assert!(page_err(&c).await, "the third is over the budget");
    });
}

/// M12: the module sees `cx.run` in `apply` for a run seat and `None` for a person - and the same after `introduce`.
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
