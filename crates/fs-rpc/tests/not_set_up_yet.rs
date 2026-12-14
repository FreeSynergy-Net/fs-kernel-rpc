//! The empty door and the decorator `NotSetUpYet` (card P5-1): before "me" nothing reaches a module, after the hand-over the
//! module's own door decides.
//!
//! Pattern: Test (in-process: the capability of a connection is called directly, no socket; one `LocalSet` per test).
#![allow(clippy::field_reassign_with_default, clippy::unused_async_trait_impl)]

mod guarded_support;

use capnp::capability::FromClientHook;
use fs_interfaces::formsource_capnp::form_source;
use fs_interfaces::module::kinds;
use fs_interfaces::object::Keyed;
use fs_interfaces::owner::OwnerProblem;
use fs_interfaces::owner::fake::person;
use fs_rpc::{Caller, Guarded, NotSetUpYet, PerConnection, Problem, ProviderName, Readiness};
use fs_types::CheckedName;
use guarded_support::client::{ALICE, BOB, ports, run};
use guarded_support::{CREATE, Notes, Rules};

type Door = NotSetUpYet<Guarded<Notes>>;

fn door() -> Door {
    NotSetUpYet::new(ProviderName::parse("test.waiting").expect("a provider"))
}

fn connect(door: &mut Door, who: &str) -> form_source::Client {
    FromClientHook::new(door.bootstrap(&Caller::new(who, None)).hook)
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

/// The module's own door, with the rules of the notes module: Alice may create, Bob may not set what he does not own.
fn module_doors() -> Guarded<Notes> {
    Guarded::new(Notes::new(Rules::default()), ports())
}

/// What a call answered, reduced to the kind word and the status of its problem.
#[derive(Debug, PartialEq, Eq)]
struct Said(String, u16);

fn said_of(error: &capnp::Error) -> Said {
    let p = Problem::from_error(error).expect("the error carries a problem");
    Said(p.problem_type, p.status)
}

fn refused(kind: &str, status: u16) -> Said {
    Said(format!("form-source-{kind}"), status)
}

async fn read(c: &form_source::Client) -> Result<(usize, String, String, bool), capnp::Error> {
    let mut req = c.page_request();
    req.get().set_form("notes@1.0.0");
    let r = req.send().promise.await?;
    let page = r.get()?.get_page()?;
    let (kind, text) = if page.has_notice() {
        let n = page.get_notice()?;
        (n.get_kind()?.to_string()?, n.get_text()?.to_string()?)
    } else {
        (String::new(), String::new())
    };
    let next_empty = r.get()?.get_next()?.get_opaque()?.is_empty();
    Ok((page.get_records()?.len() as usize, kind, text, next_empty))
}

/// The problem of a refused write (`failed` + `problem`), whichever write call it came from.
fn failed_with(
    failed: bool,
    problem: capnp::Result<fs_interfaces::common_capnp::problem::Reader<'_>>,
) -> Said {
    assert!(failed, "a write before me must fail");
    let p = problem.unwrap();
    Said(p.get_type().unwrap().to_string().unwrap(), p.get_status())
}

/// A call that answered without an error is "answered" (it must not); an error is read as its problem.
fn plain<T>(r: Result<T, capnp::Error>) -> Said {
    r.map_or_else(|e| said_of(&e), |_| Said("answered".into(), 200))
}

/// What `invoke` answered.
async fn write(c: &form_source::Client) -> Result<Said, capnp::Error> {
    let mut req = c.invoke_request();
    req.get().set_command(CREATE);
    let r = req.send().promise.await?;
    let a = r.get()?;
    Ok(failed_with(a.get_failed(), a.get_problem()))
}

/// Every call but `hello` and `page`: each is refused, none is answered.
async fn the_other_calls(c: &form_source::Client) -> Vec<(&'static str, Said)> {
    let invoke = write(c).await.unwrap_or_else(|e| said_of(&e));
    let mut req = c.invoke_if_request();
    req.get().set_command(CREATE);
    let invoke_if = match req.send().promise.await {
        Ok(r) => failed_with(
            r.get().unwrap().get_failed(),
            r.get().unwrap().get_problem(),
        ),
        Err(e) => said_of(&e),
    };
    let revert = match c.revert_request().send().promise.await {
        Ok(r) => failed_with(
            r.get().unwrap().get_failed(),
            r.get().unwrap().get_problem(),
        ),
        Err(e) => said_of(&e),
    };
    vec![
        ("invoke", invoke),
        ("invokeIf", invoke_if),
        ("revert", revert),
        ("blob", plain(c.blob_request().send().promise.await)),
        ("changes", plain(c.changes_request().send().promise.await)),
        (
            "introduce",
            plain(c.introduce_request().send().promise.await),
        ),
        ("tree", plain(c.tree_request().send().promise.await)),
        ("watch", plain(c.watch_request().send().promise.await)),
    ]
}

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

#[test]
fn the_hand_over_gives_new_connections_the_module_and_old_ones_disconnected() {
    run(async {
        let mut d = door();
        d.told(no_me());
        let old = connect(&mut d, "alice");
        assert!(read(&old).await.is_ok());
        d.hand_over(module_doors());
        assert_eq!(d.readiness(), Readiness::Ready);
        // An old connection says "connect again" on every kind of call.
        let gone = read(&old).await.unwrap_err();
        assert_eq!(gone.kind, capnp::ErrorKind::Disconnected);
        assert!(fs_rpc::client::connection_lost(&gone));
        let hello = old.hello_request().send().promise.await;
        assert_eq!(
            hello.err().map(|e| e.kind),
            Some(capnp::ErrorKind::Disconnected)
        );
        let write = write(&old).await;
        assert_eq!(write.unwrap_err().kind, capnp::ErrorKind::Disconnected);
        // A new connection is the module's own door: its level, its provider, a page without a notice.
        let new = connect(&mut d, "alice");
        let hello = new.hello_request().send().promise.await.unwrap();
        assert_ne!(hello.get().unwrap().get_level(), 1);
        assert_eq!(
            hello
                .get()
                .unwrap()
                .get_provider()
                .unwrap()
                .to_string()
                .unwrap(),
            "test.notes"
        );
        let (_, kind, _, _) = read(&new).await.expect("the module reads");
        assert_eq!(kind, "", "no notice after the hand-over");
    });
}

#[test]
fn after_the_hand_over_the_modules_own_rules_decide() {
    run(async {
        let rules = Rules::default();
        let notes = Notes::new(rules.clone());
        rules
            .owners
            .lock()
            .unwrap()
            .insert("note-1".into(), person(ALICE));
        let mut d = door();
        d.told(no_me());
        d.hand_over(Guarded::new(notes, ports()));
        let alice = connect(&mut d, "alice");
        let ok = guarded_support::client::invoke(&alice, CREATE, "", &[("text", "hi")]).await;
        assert!(!ok.failed, "{ok:?}");
        // A person who owns nothing is still forbidden by the module's rules: the decorator adds no right and takes none.
        let bob = connect(&mut d, "bob");
        let no =
            guarded_support::client::invoke(&bob, "note.set", "note-1", &[("text", "x")]).await;
        assert!(no.failed);
        assert_eq!(
            (no.kind.as_str(), no.status),
            ("form-source-forbidden", 403)
        );
        // Somebody the system does not know is refused whole.
        let nobody = connect(&mut d, "nobody");
        let none = guarded_support::client::invoke(&nobody, CREATE, "", &[("text", "x")]).await;
        assert_eq!(none.status, 403);
        let _ = BOB;
    });
}

#[test]
fn a_second_hand_over_is_ignored_and_told_after_it_changes_nothing() {
    run(async {
        let first = Rules::default();
        let mut d = door();
        d.hand_over(Guarded::new(Notes::new(first.clone()), ports()));
        let second = Rules::default();
        second.refuse_all.lock().unwrap().replace("second".into());
        d.hand_over(Guarded::new(Notes::new(second), ports()));
        d.told(no_me());
        let c = connect(&mut d, "alice");
        let w = guarded_support::client::invoke(&c, CREATE, "", &[("text", "hi")]).await;
        assert!(!w.failed, "the first doors stay: {w:?}");
        // A connection of the waiting time stays told "connect again": a late `told` does not bring the empty door back.
        let mut late = door();
        let old = connect(&mut late, "alice");
        late.hand_over(module_doors());
        late.told(no_me());
        assert_eq!(
            read(&old).await.unwrap_err().kind,
            capnp::ErrorKind::Disconnected
        );
        assert!(!first.asked.lock().unwrap().is_empty());
    });
}
