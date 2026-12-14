//! The empty door and the decorator `NotSetUpYet` (card P5-1): before "me" nothing reaches a module, after the hand-over the
//! module's own door decides.
//!
//! Pattern: Test (in-process: the capability of a connection is called directly, no socket; one `LocalSet` per test).
#![allow(clippy::field_reassign_with_default, clippy::unused_async_trait_impl)]

mod guarded_support;
mod not_set_up_support;

use fs_interfaces::module::kinds;
use fs_interfaces::object::Keyed;
use fs_interfaces::owner::OwnerProblem;
use fs_rpc::Readiness;
use guarded_support::client::run;
use not_set_up_support::*;

#[test]
fn before_anything_is_heard_every_call_fails_closed() {
    run(async {
        let mut d = door();
        let c = connect(&mut d, "alice");
        let want = refused("unavailable", 503);
        assert_eq!(said_of(&read(&c).await.unwrap_err()), want);
        for (name, got) in the_other_calls(&c).await {
            assert_eq!(got, want, "{name}");
        }
        assert_eq!(d.readiness(), Readiness::Waiting);
    });
}

#[test]
fn no_me_reads_an_empty_page_with_the_notice_and_refuses_every_write() {
    run(async {
        let mut d = door();
        d.told(no_me());
        let c = connect(&mut d, "alice");
        let (records, kind, text, next_empty) = read(&c).await.expect("an empty page");
        assert_eq!(records, 0);
        assert_eq!(kind, kinds::NOT_SET_UP_YET.key());
        assert_eq!(text, "common.not-set-up-yet");
        assert!(next_empty);
        let want = refused("not-set-up-yet", 503);
        for (name, got) in the_other_calls(&c).await {
            assert_eq!(got, want, "{name}");
        }
    });
}

#[test]
fn hello_says_level_one_and_the_provider_it_was_given() {
    run(async {
        let mut d = door();
        let c = connect(&mut d, "alice");
        let r = c.hello_request().send().promise.await.unwrap();
        assert_eq!(r.get().unwrap().get_level(), 1);
        assert_eq!(
            r.get()
                .unwrap()
                .get_provider()
                .unwrap()
                .to_string()
                .unwrap(),
            "test.waiting"
        );
    });
}

#[test]
fn any_other_problem_refuses_the_read_and_gives_no_notice() {
    run(async {
        for problem in [
            unreachable(),
            OwnerProblem::Invalid {
                reason: "bad".into(),
            },
        ] {
            let mut d = door();
            d.told(problem);
            let c = connect(&mut d, "alice");
            assert_eq!(
                said_of(&read(&c).await.unwrap_err()),
                refused("unavailable", 503)
            );
            for (name, got) in the_other_calls(&c).await {
                assert_eq!(got, refused("unavailable", 503), "{name}");
            }
        }
    });
}

#[test]
fn told_switches_a_connection_that_exists_already() {
    run(async {
        let mut d = door();
        let c = connect(&mut d, "alice");
        d.told(no_me());
        assert!(read(&c).await.is_ok());
        d.told(unreachable());
        assert!(
            read(&c).await.is_err(),
            "the same connection hears the newer answer"
        );
        d.told(no_me());
        assert!(read(&c).await.is_ok());
    });
}
