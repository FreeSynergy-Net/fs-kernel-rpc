//! Who hears of a change (door review S-1, S-2), each row in BOTH link modes: a run seat gets no `watch` at all, and a
//! record struck from the page has no change in `changes` or `watch`.
//!
//! Pattern: Test (a fake `Permits`; every connection is the person Alice, so both link modes seat the same one).

mod guarded_profile_support;
mod guarded_support;
#[path = "guarded_support/link.rs"]
mod link;
mod reach_support;
mod typed_support;

use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::Actor;
use fs_kernel_interfaces::object::Keyed as _;
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_types::Utc;
use fs_kernel_way::Caller;
use fs_rpc::{Ports, WATCH_COMMAND};
use guarded_profile_support::{FakePermits, permit, start};
use guarded_support::client::{ALICE, invoke, page_err, run, wait_for, watch_in};
use guarded_support::held::Held;
use guarded_support::{CREATE, Notes, Rules, SET};
use link::BOTH;

fn notes() -> (Held<Notes>, Rules) {
    let rules = Rules::default();
    let ports =
        Ports::new(|_: &Caller| Actor::Person, |_: &Caller| Some(person(ALICE))).with_permits(
            FakePermits::of(&[("reader", permit(&["form.read", WATCH_COMMAND], 2))]),
        );
    (Held::new(Notes::new(rules.clone()), ports), rules)
}

async fn changed(c: &form_source::Client) -> Vec<String> {
    let answer = c.changes_request().send().promise.await.unwrap();
    let items = answer.get().unwrap().get_items().unwrap();
    items
        .iter()
        .map(|i| i.get_object().unwrap().to_string().unwrap())
        .collect()
}

async fn paged(c: &form_source::Client) -> Vec<String> {
    let mut req = c.page_request();
    req.get().set_form("notes@1.0.0");
    req.get().set_limit(100);
    let answer = req.send().promise.await.unwrap();
    let records = answer.get().unwrap().get_page().unwrap();
    let records = records.get_records().unwrap();
    records
        .iter()
        .map(|r| r.get_id().unwrap().to_string().unwrap())
        .collect()
}

/// S-1: the profile lists `change.watch` and has budget left, and the run is refused all the same: nothing is
/// subscribed, nothing is pushed, and the refusal costs no step (both steps are left for the two reads).
#[test]
fn a_run_seat_gets_no_watch() {
    run(async {
        for link in BOTH {
            let (g, _) = notes();
            let (of_run, _keep) = link.open(&g, Some(start("alice", "reader"))).await;
            let (heard, _, answer) = watch_in(&of_run, "").await;
            let error = answer.err().map(|e| e.to_string());
            assert!(
                error.as_deref().is_some_and(|e| e.contains("forbidden")),
                "{link:?}: {error:?}"
            );
            assert_eq!(g.hub().watchers(), 0, "{link:?}: subscribed");

            let (person_link, _keep_person) = link.open(&g, None).await;
            let (seen, _, answer) = watch_in(&person_link, "").await;
            assert!(answer.is_ok(), "{link:?}: a person watches as before");
            assert!(
                !invoke(&person_link, CREATE, "", &[("text", "x")])
                    .await
                    .failed
            );
            wait_for(|| !seen.borrow().is_empty()).await;
            assert!(heard.borrow().is_empty(), "{link:?}: pushed to a run");

            assert!(!page_err(&of_run).await, "{link:?}: the first step");
            assert!(!page_err(&of_run).await, "{link:?}: the second step");
            assert!(page_err(&of_run).await, "{link:?}: over the budget");
        }
    });
}

/// S-1 at the door of a module's own contract: `Ports::clears` refuses `change.watch` to a run seat.
#[test]
fn a_run_seat_is_not_cleared_for_change_watch() {
    run(async {
        let (g, _) = notes();
        let seat = g
            .ports()
            .seat(&Caller::made_up("x", None), Some(start("alice", "reader")))
            .expect("seat");
        let no = g
            .ports()
            .clears(&seat, WATCH_COMMAND, Utc::from_millis(0))
            .await
            .expect_err("a run watches nothing");
        assert_eq!(no.kind().key(), "forbidden");
    });
}

/// S-2: a record struck from the page has no change in `changes` or `watch`, although the rules allow `change.watch` on
/// it; and a readable record without `change.watch` has none either (both rights are asked).
#[test]
fn a_record_struck_from_the_page_has_no_change_in_changes_or_watch() {
    run(async {
        for link in BOTH {
            let (g, rules) = notes();
            let (c, _keep) = link.open(&g, None).await;
            let (seen, _, answer) = watch_in(&c, "").await;
            assert!(answer.is_ok());
            rules.unreadable.lock().unwrap().push("note-2".to_owned());
            for _ in 0..3 {
                assert!(!invoke(&c, CREATE, "", &[("text", "x")]).await.failed);
            }
            wait_for(|| seen.borrow().iter().any(|o| o == "note-3")).await;
            assert_eq!(*seen.borrow(), ["note-1", "note-3"], "{link:?}: pushed");
            assert_eq!(paged(&c).await, ["note-1", "note-3"], "{link:?}: page");
            assert_eq!(changed(&c).await, ["note-1", "note-3"], "{link:?}: changes");

            // note-1 stays readable, but the rules no longer allow `change.watch` on it.
            rules.owners.lock().unwrap().remove("note-1");
            rules.setters.lock().unwrap().push(person(ALICE));
            assert!(!invoke(&c, SET, "note-1", &[("text", "y")]).await.failed);
            assert!(!invoke(&c, CREATE, "", &[("text", "z")]).await.failed);
            wait_for(|| seen.borrow().iter().any(|o| o == "note-4")).await;
            assert_eq!(
                *seen.borrow(),
                ["note-1", "note-3", "note-4"],
                "{link:?}: pushed without change.watch"
            );
            assert_eq!(
                changed(&c).await,
                ["note-3", "note-4"],
                "{link:?}: changes without change.watch"
            );
        }
    });
}
