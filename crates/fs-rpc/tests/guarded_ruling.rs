//! The rights answer at the door: only a yes passes (DC-5c). A no, a nothing and a not-yet all stop the call, and none of
//! them waits or lets anything through; the module is never asked to apply.
//!
//! Pattern: Test Spy - the rules answer the ruling the test sets; `Notes` counts what reached `apply`.
#![allow(clippy::unused_async_trait_impl, clippy::result_large_err)]

mod guarded_support;
mod reach_support;
mod typed_support;

use fs_kernel_interfaces::decision::{Pending, Ruling};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_types::Utc;
use fs_kernel_way::Caller;
use fs_rpc::Ports;
use guarded_support::client::{connect, invoke, run};
use guarded_support::held::Held;
use guarded_support::rules::Rules;
use guarded_support::{CREATE, Notes};
use typed_support::{no, yes};

const OWNER: &str = "urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e01";

/// What a `note.create` answered under the ruling `ruling`, and how many calls reached the module.
async fn create_under(
    ruling: fs_kernel_interfaces::module::Verdict,
) -> (guarded_support::client::Wrote, usize) {
    let rules = Rules::default();
    let ports = Ports::new(
        |_: &Caller| fs_kernel_interfaces::module::Actor::Person,
        |_: &Caller| Some(person(OWNER)),
    );
    let mut g = Held::new(Notes::new(rules.clone()), ports);
    let client = connect(&mut g, "alice");
    rules.ruling.lock().unwrap().replace(ruling);
    let wrote = invoke(&client, CREATE, "", &[("text", "t")]).await;
    let reached = g.core().applied.borrow().len();
    (wrote, reached)
}

#[test]
fn a_yes_passes_and_reaches_the_module() {
    run(async {
        let (wrote, reached) = create_under(yes()).await;
        assert!(!wrote.failed, "{wrote:?}");
        assert_eq!(reached, 1);
    });
}

#[test]
fn a_no_stops_the_call_with_its_code() {
    run(async {
        let (wrote, reached) = create_under(no("not-the-owner")).await;
        assert!(wrote.failed);
        assert_eq!(
            (wrote.kind.as_str(), wrote.status),
            ("form-source-forbidden", 403)
        );
        assert_eq!(reached, 0);
    });
}

#[test]
fn a_rule_with_no_say_stops_the_call() {
    run(async {
        let (wrote, reached) = create_under(Ruling::Nothing).await;
        assert!(wrote.failed, "a nothing is never a yes");
        assert_eq!(wrote.status, 403);
        assert_eq!(reached, 0);
    });
}

#[test]
fn a_not_yet_stops_the_call_and_does_not_wait() {
    run(async {
        let pending = Pending::until(Utc::from_millis(9_999_999_999_999));
        let (wrote, reached) = create_under(Ruling::NotYet(pending)).await;
        assert!(wrote.failed, "a not-yet is never a yes");
        assert_eq!(
            (wrote.kind.as_str(), wrote.status),
            ("form-source-not-yet", 409)
        );
        assert_eq!(reached, 0);
    });
}
