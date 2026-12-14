//! The hand-over of `NotSetUpYet` (card P5-1): the module's own door decides after it, old connections are told to connect again.
//!
//! Pattern: Test (in-process: the capability of a connection is called directly, no socket; one `LocalSet` per test).
#![allow(clippy::field_reassign_with_default, clippy::unused_async_trait_impl)]

mod guarded_support;
mod not_set_up_support;

use fs_interfaces::owner::fake::person;
use fs_rpc::{Guarded, Readiness};
use guarded_support::client::{ALICE, BOB, ports, run};
use guarded_support::{CREATE, Notes, Rules};
use not_set_up_support::*;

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
