//! The rows NS1-NS4: what a service answers BEFORE "me", and when the owner source is broken.
//!
//! Pattern: Template Method steps (see `late_rows`).

use fs_kernel_interfaces::owner::OwnerProblem;

use super::calls::{Refused, all_refusals, client, hello, page, page_settled};
use super::running::{Running, block, until};
use super::scripted_owner::ScriptedOwner;
use crate::DoorStart;

pub(super) const NOT_SET_UP: &str = "form-source-not-set-up-yet";
pub(super) const UNAVAILABLE: &str = "form-source-unavailable";

fn no_me() -> Result<fs_kernel_types::PersonRef, OwnerProblem> {
    Err(OwnerProblem::NoMe {
        hint: "scripted".into(),
    })
}

/// NS1, NS2, NS3: a source that never finds "me".
pub(super) fn waiting<S: DoorStart + Clone + Send + 'static>(
    start: &S,
    forms: &[&str],
    commands: &[&str],
) {
    let running = Running::start(start, ScriptedOwner::always(no_me()), &[]);
    block(async {
        let c = client(&running.socket).await;
        until("NS1", "the first answer of the source", || {
            running.owner.asked().0 >= 1
        })
        .await;
        for form in forms {
            let seen = page_settled(&c.client, form, UNAVAILABLE)
                .await
                .expect("NS1: a page is answered");
            assert_eq!(
                (seen.records, seen.next.as_str(), seen.has_total),
                (0, "", false),
                "NS1 {form}"
            );
            let notice = seen.notice.expect("NS1: the page carries the notice");
            assert_eq!(
                (notice.0.as_str(), notice.1.as_str()),
                ("not-set-up-yet", "common.not-set-up-yet"),
                "NS1 {form}"
            );
        }
        for got in all_refusals(&c.client, commands).await {
            assert_eq!(got, Refused::new(NOT_SET_UP, 503), "NS2");
        }
        let held = std::fs::read_dir(&running.data).map_or(0, Iterator::count);
        assert_eq!(held, 0, "NS2: the data folder holds a store before \"me\"");
        let (level, provider) = hello(&c.client).await.expect("NS3: hello is answered");
        assert_eq!((level, provider), (1, start.provider().to_string()), "NS3");
    });
}

/// NS4: a source that is unreachable, invalid, or panics.
pub(super) fn other_problems<S: DoorStart + Clone + Send + 'static>(
    start: &S,
    forms: &[&str],
    commands: &[&str],
) {
    let down = OwnerProblem::Unreachable {
        reason: "scripted".into(),
    };
    let bad = OwnerProblem::Invalid {
        reason: "scripted".into(),
    };
    for owner in [
        ScriptedOwner::always(Err(down)),
        ScriptedOwner::always(Err(bad)),
        ScriptedOwner::panicking(),
    ] {
        let running = Running::start(start, owner, &[]);
        block(async {
            let c = client(&running.socket).await;
            until("NS4", "two asks", || running.owner.asked().0 >= 2).await;
            for form in forms {
                let got = page(&c.client, form)
                    .await
                    .expect_err("NS4: never an empty page");
                assert_eq!(got, Refused::new(UNAVAILABLE, 503), "NS4 {form}");
            }
            for got in all_refusals(&c.client, commands).await {
                assert_eq!(got, Refused::new(UNAVAILABLE, 503), "NS4");
            }
            assert!(running.serving(), "NS4: a broken source ends the service");
        });
    }
}
