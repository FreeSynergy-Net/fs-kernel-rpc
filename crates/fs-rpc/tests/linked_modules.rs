//! `hold_linked`: several modules on one thread - the order of needs, the owner from one source, the seats of the root, and
//! the end of one module that waits for its writes. What the doors are handed to redeem at: `linked_redeem.rs`.
//!
//! Pattern: Test (in-process, jobs of `Hold::call`; the makers are test doubles over the notes module).

mod guarded_support;
mod linked_support;
mod reach_support;
mod typed_support;

use std::collections::BTreeMap;
use std::io;
use std::sync::atomic::Ordering;
use std::time::Duration;

use capnp::capability::FromClientHook;
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::Actor;
use fs_kernel_interfaces::owner::fake::person;
use fs_rpc::{Composition, FixedActor, Hold, hold_linked};
use guarded_support::CREATE;
use guarded_support::client::{ALICE, BOB, invoke_if};
use linked_support::{composition, maker, registry, slow_write, source};

const LIMIT: Duration = Duration::from_secs(10);

/// The root names each of `links` a person.
fn persons(composition: Composition, links: &[&str]) -> Composition {
    links.iter().fold(composition, |c, link| {
        c.with_link_actor(*link, FixedActor(Actor::Person))
    })
}

fn create(hold: &Hold) -> (bool, u16) {
    hold.call(
        Box::new(|c| {
            Box::pin(async move {
                let c: form_source::Client = FromClientHook::new(c.hook);
                let w = invoke_if(&c, CREATE, "", &[("text", "x")], "").await;
                Ok((w.failed, w.status))
            })
        }),
        LIMIT,
    )
    .unwrap()
}

fn refusal(result: io::Result<BTreeMap<String, Hold>>) -> io::ErrorKind {
    match result {
        Ok(_) => panic!("the modules were held"),
        Err(e) => e.kind(),
    }
}

/// `c` is named before `b` by its key order and needs it: made after it, on the same thread, with the owner of `a` although
/// `b` claims another one.
#[test]
fn modules_share_a_thread_and_get_the_owner_of_the_one_source() {
    let (a, seen_a) = source();
    let (mut b, seen_b) = maker("c", &["a"]);
    b.me = Some(BOB);
    let (c, seen_c) = maker("b", &["c"]);
    let rules = c.rules.clone();
    let held = hold_linked(
        persons(composition(), &["a", "b", "c"]),
        registry(vec![a, b, c]),
    )
    .unwrap();
    assert_eq!(held.len(), 3);
    let thread = seen_a.thread.lock().unwrap().unwrap();
    assert_eq!(*seen_b.thread.lock().unwrap(), Some(thread));
    assert_eq!(*seen_c.thread.lock().unwrap(), Some(thread));
    assert_eq!(*seen_a.owner.lock().unwrap(), None);
    assert_eq!(*seen_b.owner.lock().unwrap(), Some(person(ALICE)));
    assert_eq!(*seen_c.owner.lock().unwrap(), Some(person(ALICE)));
    assert_eq!(create(&held["b"]), (false, 0));
    assert_eq!(
        rules.asked.lock().unwrap().last().unwrap().person,
        person(ALICE)
    );
}

/// A root that says nothing about who is a person gets bots, also where the caller carries the id of the user: nothing is
/// written.
#[test]
fn without_a_named_actor_a_link_is_a_bot() {
    for composition in [
        composition(),
        composition().as_os_user(fs_kernel_way::own_caller().unwrap()),
    ] {
        let (a, _) = source();
        let held = hold_linked(composition, registry(vec![a])).unwrap();
        assert_eq!(create(&held["a"]), (true, 403));
    }
}

/// The actor is named per link: the one named a person writes, the one beside it does not.
#[test]
fn an_actor_named_for_one_link_holds_for_that_link_only() {
    let (a, _) = source();
    let (b, _) = maker("b", &["a"]);
    let held = hold_linked(persons(composition(), &["b"]), registry(vec![a, b])).unwrap();
    assert_eq!(create(&held["b"]), (false, 0));
    assert_eq!(create(&held["a"]), (true, 403));
}

/// Dropping one handle asks its stop and waits for its write; the other module still answers.
#[test]
fn dropping_one_handle_waits_for_its_write_and_leaves_the_others() {
    let (a, _) = source();
    let (b, seen_b) = maker("b", &["a"]);
    let mut held = hold_linked(
        persons(composition(), &["a", "b", "c"]),
        registry(vec![a, b]),
    )
    .unwrap();
    let dropped = held.remove("b").unwrap();
    let (stop, underway) = seen_b.ending.lock().unwrap().clone().unwrap();
    let written = seen_b.written.clone();
    let flag = written.clone();
    dropped
        .call(
            Box::new(move |_| {
                Box::pin(async move {
                    slow_write(underway, flag);
                    tokio::task::yield_now().await;
                    Ok(())
                })
            }),
            LIMIT,
        )
        .unwrap();
    assert!(!written.load(Ordering::SeqCst));
    drop(dropped);
    assert!(written.load(Ordering::SeqCst));
    // The stop was asked: the wait ends at once.
    futures::executor::block_on(stop.requested());
    assert_eq!(create(&held["a"]), (false, 0));
}

/// A module that asks its own stop ends; its handle answers `NotConnected`, the others go on.
#[test]
fn a_requested_stop_ends_that_module_only() {
    let (a, _) = source();
    let (b, seen_b) = maker("b", &[]);
    let held = hold_linked(
        persons(composition(), &["a", "b", "c"]),
        registry(vec![a, b]),
    )
    .unwrap();
    seen_b.ending.lock().unwrap().as_ref().unwrap().0.request();
    let ended = (0..100).any(|_| {
        std::thread::sleep(Duration::from_millis(10));
        held["b"]
            .call(Box::new(|_| Box::pin(async { Ok(()) })), LIMIT)
            .is_err_and(|e| e.kind() == io::ErrorKind::NotConnected)
    });
    assert!(ended);
    assert_eq!(create(&held["a"]), (false, 0));
}

#[test]
fn needs_that_cannot_be_met_make_nothing() {
    for needs in [&["gone"] as &'static [&'static str], &["b"]] {
        let (a, seen_a) = source();
        let (b, _) = maker("b", needs);
        let result = hold_linked(composition(), registry(vec![a, b]));
        assert_eq!(refusal(result), io::ErrorKind::InvalidInput);
        assert_eq!(seen_a.makes.load(Ordering::SeqCst), 0);
    }
    let (mut a, _) = source();
    a.needs = &["b"];
    let (b, _) = maker("b", &[]);
    let result = hold_linked(composition(), registry(vec![a, b]));
    assert_eq!(refusal(result), io::ErrorKind::InvalidInput);
}

/// No owner from the source: the start goes on; a module that needs the owner is not made and refuses `owner-no-me` (503).
#[test]
fn a_source_without_an_owner_lets_the_start_go_on_and_refuses_the_modules_that_need_one() {
    let (a, _) = maker("a", &[]);
    let (b, seen_b) = maker("b", &[]);
    let holds = hold_linked(composition(), registry(vec![a, b])).expect("the start goes on");
    assert_eq!(seen_b.makes.load(Ordering::SeqCst), 0);
    assert_eq!(create(&holds["b"]), (true, 503));
}

/// A later maker fails: the error comes back, and what an earlier one was writing is finished first.
#[test]
fn a_failing_maker_waits_for_the_writes_of_those_before_it() {
    let (mut a, seen_a) = source();
    a.writes_at_start = true;
    let (mut b, _) = maker("b", &["a"]);
    b.fails = true;
    let result = hold_linked(composition(), registry(vec![a, b]));
    assert_eq!(refusal(result), io::ErrorKind::Other);
    assert!(seen_a.written.load(Ordering::SeqCst));
}

/// The caller of the linked connection is the id the root passes, not a word.
#[test]
fn as_os_user_the_linked_caller_carries_the_id_the_root_passes() {
    let (a, _) = source();
    let ids = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = ids.clone();
    let composition = composition()
        .as_os_user(fs_kernel_way::Caller::made_up("4711", None))
        .with_link_actor("a", move |caller: &fs_kernel_way::Caller| {
            seen.lock().unwrap().push(caller.id().to_owned());
            Actor::Person
        });
    let held = hold_linked(composition, registry(vec![a])).unwrap();
    assert_eq!(create(&held["a"]), (false, 0));
    let ids = ids.lock().unwrap();
    assert!(
        !ids.is_empty() && ids.iter().all(|id| id == "4711"),
        "{ids:?}"
    );
}

/// A root whose module `a` lives at `place` (the rows that use it are Unix-only: a symlink, an other-writable folder).
#[cfg(unix)]
fn composition_at(place: std::path::PathBuf) -> Composition {
    persons(Composition::new("a", move |_| place.clone()), &["a"])
}

/// The place of a module is a link, or lies below a folder others can change: the root refuses it with `data-dir-not-private`
/// (the cause is in the text) and starts nothing of the module (L1; hand mutants: the root prepares the PARENT of the place, or
/// takes the place as it is, without the check).
#[cfg(unix)]
#[test]
fn a_module_place_that_is_not_private_ends_the_start_and_starts_nothing() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("real");
    std::fs::create_dir(&real).unwrap();
    let link = dir.path().join("link");
    symlink(&real, &link).unwrap();
    let open = dir.path().join("open");
    std::fs::create_dir(&open).unwrap();
    std::fs::set_permissions(&open, PermissionsExt::from_mode(0o777)).unwrap();
    for (place, cause) in [(link, "symlink"), (open.join("data"), "ancestor")] {
        let (a, seen) = source();
        let result = hold_linked(composition_at(place), registry(vec![a]));
        let Err(e) = result else {
            panic!("the module was held over a place that is not private ({cause})")
        };
        assert_eq!(e.kind(), io::ErrorKind::PermissionDenied, "{cause}");
        assert!(e.to_string().contains(cause), "{cause}: {e}");
        assert!(
            seen.thread.lock().unwrap().is_none(),
            "nothing of the module was started ({cause})"
        );
    }
}

/// A place below an allowed link is held at its checked path (the module gets the folder that was checked).
#[cfg(unix)]
#[test]
fn a_module_place_is_held_where_it_was_checked() {
    let dir = tempfile::tempdir().unwrap();
    let (a, seen) = source();
    let held = hold_linked(composition_at(dir.path().join("data")), registry(vec![a])).unwrap();
    assert_eq!(held.len(), 1);
    assert!(dir.path().join("data").is_dir(), "made private on the way");
    assert!(seen.thread.lock().unwrap().is_some());
}
