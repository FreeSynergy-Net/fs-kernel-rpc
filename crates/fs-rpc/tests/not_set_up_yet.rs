//! A service that waits for its owner (`NotSetUpYet` + the empty door): what each call answers before, during and after the
//! hand-over, and that nothing reaches the module before it.
//!
//! Pattern: Test (in-process: the capability of a connection is called directly, no socket; one `LocalSet` per test).
#![allow(clippy::field_reassign_with_default, clippy::unused_async_trait_impl)]

mod guarded_support;
mod reach_support;
mod typed_support;

use std::rc::Rc;

use capnp::capability::{Client, FromClientHook};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::owner::OwnerProblem;
use fs_kernel_types::CheckedName;
use fs_kernel_way::Caller;
use fs_rpc::{NotSetUpYet, PerConnection, Problem, ProviderName, Readiness};
use guarded_support::client::*;
use guarded_support::held::Held;
use guarded_support::{CREATE, Notes, Rules};

/// The module door behind the decorator; the test keeps its own handle on the module.
struct Door(Held<Notes>);

impl PerConnection for Door {
    fn bootstrap(&mut self, caller: &Caller) -> Client {
        self.0.connect(caller).client
    }
}

fn door() -> (Door, Rc<Notes>) {
    let held = Held::new(Notes::new(Rules::default()), ports());
    let core = held.core().clone();
    (Door(held), core)
}

fn waiting() -> NotSetUpYet<Door> {
    NotSetUpYet::new(ProviderName::parse("note").unwrap())
}

fn connect_late(late: &mut NotSetUpYet<Door>) -> form_source::Client {
    FromClientHook::new(late.bootstrap(&Caller::made_up("alice", None)).hook)
}

fn no_me() -> OwnerProblem {
    OwnerProblem::NoMe {
        hint: "not yet".into(),
    }
}

fn unreachable() -> OwnerProblem {
    OwnerProblem::Unreachable {
        reason: "down".into(),
    }
}

/// The problem a failed call carries: (type, status).
fn refused(e: &capnp::Error) -> (String, u16) {
    let p = Problem::from_error(e).expect("a problem");
    (p.problem_type, p.status)
}

const NOT_SET_UP: &str = "form-source-not-set-up-yet";
const UNAVAILABLE: &str = "form-source-unavailable";

async fn read_page(
    door: &form_source::Client,
) -> capnp::Result<(usize, String, bool, String, String)> {
    let mut req = door.page_request();
    req.get().set_form("notes@1.0.0");
    let response = req.send().promise.await?;
    let answer = response.get()?;
    let page = answer.get_page()?;
    let (kind, text) = if page.has_notice() {
        let n = page.get_notice()?;
        (n.get_kind()?.to_string()?, n.get_text()?.to_string()?)
    } else {
        (String::new(), String::new())
    };
    Ok((
        page.get_records()?.len() as usize,
        String::from_utf8(answer.get_next()?.get_opaque()?.to_vec()).unwrap(),
        page.get_has_total(),
        kind,
        text,
    ))
}

/// Every call that has no module behind it: what it answers (type, status). Writes answer `failed` + problem.
async fn all_calls(door: &form_source::Client) -> Vec<(String, u16)> {
    let mut got = Vec::new();
    let wrote = invoke(door, CREATE, "", &[("text", "x")]).await;
    got.push((wrote.kind, wrote.status));
    let wrote = invoke_if(door, CREATE, "", &[("text", "x")], "").await;
    got.push((wrote.kind, wrote.status));
    let reply = door.invoke_by_request().send().promise.await.unwrap();
    assert!(reply.get().unwrap().get_failed());
    let problem = reply.get().unwrap().get_problem().unwrap();
    got.push((
        problem.get_type().unwrap().to_string().unwrap(),
        problem.get_status(),
    ));
    let req = door.revert_request();
    let reply = req.send().promise.await.unwrap();
    assert!(reply.get().unwrap().get_failed());
    let problem = reply.get().unwrap().get_problem().unwrap();
    got.push((
        problem.get_type().unwrap().to_string().unwrap(),
        problem.get_status(),
    ));
    let e = door.blob_request().send().promise.await.err().unwrap();
    got.push(refused(&e));
    let e = door.changes_request().send().promise.await.err().unwrap();
    got.push(refused(&e));
    let e = door.tree_request().send().promise.await.err().unwrap();
    got.push(refused(&e));
    let e = door.introduce_request().send().promise.await.err().unwrap();
    got.push(refused(&e));
    let e = door.watch_request().send().promise.await.err().unwrap();
    got.push(refused(&e));
    got
}

#[test]
fn a_waiting_page_is_empty_with_the_notice() {
    run(async {
        let mut late = waiting();
        late.told(no_me());
        let c = connect_late(&mut late);
        let (records, next, total, kind, text) = read_page(&c).await.unwrap();
        assert_eq!((records, next.as_str(), total), (0, "", false));
        assert_eq!(
            (kind.as_str(), text.as_str()),
            ("not-set-up-yet", "common.not-set-up-yet")
        );
        assert_eq!(late.readiness(), Readiness::Waiting);
    });
}

#[test]
fn every_other_call_is_refused_not_set_up_yet() {
    run(async {
        // Before the hand-over the decorator holds no module at all (`Stage::Waiting` has no door): there is nothing to reach.
        let mut late = waiting();
        late.told(no_me());
        let c = connect_late(&mut late);
        for got in all_calls(&c).await {
            assert_eq!(got, (NOT_SET_UP.to_owned(), 503));
        }
    });
}

#[test]
fn hello_says_level_one_and_the_provider() {
    run(async {
        let mut late = waiting();
        let c = connect_late(&mut late);
        let r = c.hello_request().send().promise.await.unwrap();
        let a = r.get().unwrap();
        assert_eq!(a.get_level(), 1);
        assert_eq!(a.get_provider().unwrap().to_string().unwrap(), "note");
    });
}

#[test]
fn other_problems_and_silence_fail_closed() {
    run(async {
        let mut late = waiting();
        let c = connect_late(&mut late);
        // Nothing heard yet: closed, never an empty page.
        assert_eq!(
            refused(&read_page(&c).await.unwrap_err()),
            (UNAVAILABLE.to_owned(), 503)
        );
        for problem in [
            unreachable(),
            OwnerProblem::Invalid {
                reason: "bad".into(),
            },
        ] {
            late.told(problem);
            assert_eq!(
                refused(&read_page(&c).await.unwrap_err()),
                (UNAVAILABLE.to_owned(), 503)
            );
            for got in all_calls(&c).await {
                assert_eq!(got, (UNAVAILABLE.to_owned(), 503));
            }
        }
    });
}

#[test]
fn told_switches_a_live_connection() {
    run(async {
        let mut late = waiting();
        let c = connect_late(&mut late);
        late.told(no_me());
        assert_eq!(read_page(&c).await.unwrap().3, "not-set-up-yet");
        late.told(unreachable());
        assert!(read_page(&c).await.is_err());
        late.told(no_me());
        assert_eq!(read_page(&c).await.unwrap().3, "not-set-up-yet");
    });
}

#[test]
fn the_hand_over_gives_new_connections_the_module_and_tells_old_ones_to_connect_again() {
    run(async {
        let (module, core) = door();
        let mut late = waiting();
        late.told(no_me());
        let old = connect_late(&mut late);
        late.hand_over(module);
        assert_eq!(late.readiness(), Readiness::Ready);
        // The old connection: connect again, on every kind of call.
        let e = read_page(&old).await.unwrap_err();
        assert_eq!(e.kind, capnp::ErrorKind::Disconnected);
        let e = old.hello_request().send().promise.await.err().unwrap();
        assert_eq!(e.kind, capnp::ErrorKind::Disconnected);
        let e = old.invoke_request().send().promise.await.err().unwrap();
        assert_eq!(e.kind, capnp::ErrorKind::Disconnected);
        let e = old.invoke_by_request().send().promise.await.err().unwrap();
        assert_eq!(e.kind, capnp::ErrorKind::Disconnected);
        // The new one: the module's own door, with its own rules.
        let new = connect_late(&mut late);
        let r = new.hello_request().send().promise.await.unwrap();
        assert_eq!(
            r.get()
                .unwrap()
                .get_provider()
                .unwrap()
                .to_string()
                .unwrap(),
            "test.notes"
        );
        let (_, _, _, kind, _) = read_page(&new).await.unwrap();
        assert_eq!(kind, "");
        assert!(!invoke(&new, CREATE, "", &[("text", "hi")]).await.failed);
        assert_eq!(core.applied.borrow().len(), 1);
        // A stranger is still refused by the module's own door (no person): the decorator decides nothing.
        let nobody: form_source::Client =
            FromClientHook::new(late.bootstrap(&Caller::made_up("nobody", None)).hook);
        assert_eq!(
            invoke(&nobody, CREATE, "", &[("text", "x")]).await.status,
            403
        );
        assert_eq!(core.applied.borrow().len(), 1);
    });
}

#[test]
fn a_second_hand_over_keeps_the_first_doors_and_told_after_it_changes_nothing() {
    run(async {
        let (first, core) = door();
        let (second, other) = door();
        let mut late = waiting();
        late.hand_over(first);
        late.hand_over(second);
        late.told(no_me());
        let c = connect_late(&mut late);
        assert!(!invoke(&c, CREATE, "", &[("text", "hi")]).await.failed);
        assert_eq!(
            (core.applied.borrow().len(), other.applied.borrow().len()),
            (1, 0)
        );
        assert_eq!(read_page(&c).await.unwrap().3, "");
    });
}
