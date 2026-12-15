//! The lock of one start, with a made-up gate (the real one is a mutex of the system, tried in `mutex.rs` on Windows).
//! Pattern: Test double (a gate that remembers who holds a name) + Mutant-proof.

use std::cell::RefCell;
use std::io;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use super::{LOCK_STEM, SESSION_SCOPE, SessionName, StartGate, take};
use crate::transport::Owner;

/// Names that are held right now; a hold ends when the `Held` is dropped.
#[derive(Default)]
struct Names(Rc<RefCell<Vec<String>>>);

struct Held(Rc<RefCell<Vec<String>>>, String);

impl Drop for Held {
    fn drop(&mut self) {
        self.0.borrow_mut().retain(|n| *n != self.1);
    }
}

impl StartGate for Names {
    type Held = Held;

    fn try_take(&self, name: &SessionName) -> io::Result<Option<Held>> {
        let mut held = self.0.borrow_mut();
        if held.iter().any(|n| n == name.as_str()) {
            return Ok(None);
        }
        held.push(name.as_str().to_owned());
        Ok(Some(Held(Rc::clone(&self.0), name.as_str().to_owned())))
    }
}

/// A gate the system refuses, as when the name belongs to another user.
struct Refusing;

impl StartGate for Refusing {
    type Held = ();

    fn try_take(&self, _: &SessionName) -> io::Result<Option<()>> {
        Err(io::Error::from(io::ErrorKind::PermissionDenied))
    }
}

fn name(owner: &str, socket: &str) -> SessionName {
    SessionName::of(&Owner::new(owner), Path::new(socket))
}

#[test]
fn the_name_is_in_the_session_and_tells_owner_and_program_apart() {
    let a = name("S-1-5-21-1", "prog-a");
    assert!(
        a.as_str()
            .starts_with(&format!("{SESSION_SCOPE}{LOCK_STEM}"))
    );
    assert!(!a.as_str()[SESSION_SCOPE.len()..].contains('\\'));
    assert_ne!(a, name("S-1-5-21-2", "prog-a"), "another person");
    assert_ne!(a, name("S-1-5-21-1", "prog-b"), "another program");
    assert_ne!(
        a,
        name("S-1-5-21-1", "Prog-a"),
        "names are case-blind: upper case is escaped"
    );
    assert_eq!(a, name("S-1-5-21-1", "prog-a"));
    assert!(name("S-1-5-21-1", &"x".repeat(900)).as_str().len() < 200);
}

#[tokio::test(flavor = "current_thread")]
async fn a_second_starter_waits_until_the_first_is_done_and_then_goes() {
    let gate = Names::default();
    let n = name("S-1-5-21-1", "prog");
    let first = take(&gate, &n).await.unwrap();
    let waiting = tokio::time::timeout(Duration::from_millis(120), take(&gate, &n)).await;
    assert!(
        waiting.is_err(),
        "the second one must wait while the first holds"
    );
    drop(first);
    let second = tokio::time::timeout(Duration::from_millis(500), take(&gate, &n)).await;
    assert!(second.is_ok(), "the second one goes once the first let go");
}

#[tokio::test(flavor = "current_thread")]
async fn two_programs_do_not_wait_for_each_other() {
    let gate = Names::default();
    let _a = take(&gate, &name("S-1-5-21-1", "a")).await.unwrap();
    let b = tokio::time::timeout(
        Duration::from_millis(200),
        take(&gate, &name("S-1-5-21-1", "b")),
    )
    .await;
    assert!(b.is_ok());
}

#[tokio::test(flavor = "current_thread")]
async fn a_gate_the_system_refuses_is_an_error_at_once_never_a_wait_and_never_a_pass() {
    let r = tokio::time::timeout(
        Duration::from_millis(500),
        take(&Refusing, &name("S-1-5-21-1", "p")),
    )
    .await;
    let err = r.expect("it must not wait").expect_err("it must not pass");
    assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
}
