//! `Start::self_caller`: the caller of the person who runs the program, handed in by the composition ROOT and by nothing
//! else (SECURITY). Without the root's word there is none.
//!
//! Pattern: Test (in-process; the makers are test doubles over the notes module).

mod guarded_support;
mod linked_support;
mod reach_support;
mod typed_support;

use fs_kernel_interfaces::module::Actor;
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_way::Caller;
use fs_rpc::{
    ActorOfConnection, AllBots, FixedPerson, OsUserIsPerson, ServerIdentity, Serving, Start,
    hold_linked, own_user_id,
};
use guarded_support::client::ALICE;
use linked_support::{composition, maker, registry, source};

fn start() -> Start {
    Start::new(unused_data(), OsUserIsPerson)
}

fn serving() -> Serving {
    Serving::new(ServerIdentity::new("test-service", "0.0.0"))
}

fn own() -> Caller {
    Caller::made_up(own_user_id().expect("the system says who runs this"), None)
}

#[test]
fn a_start_nobody_told_has_no_self_caller() {
    assert_eq!(start().self_caller(), None);
}

#[test]
fn the_root_hands_it_in() {
    let me = Caller::made_up("4711", None);
    assert_eq!(
        start().with_self_caller(me.clone()).self_caller(),
        Some(&me)
    );
}

/// The service binary: what the module asks about itself with is a person under `OsUserIsPerson`.
#[test]
fn a_service_gets_the_own_user_and_it_is_a_person() {
    let start = start().with_serving(&serving());
    let me = start.self_caller().expect("a self caller");
    assert_eq!(*me, own());
    assert_eq!(OsUserIsPerson.actor(me), Actor::Person);
    let ports = start.ports_with(FixedPerson(person(ALICE)));
    let seat = ports.seat(me, None).expect("a seat");
    assert_eq!(seat.context().actor(), Actor::Person);
}

#[test]
fn serving_keeps_what_the_root_said_in_either_order() {
    let me = Caller::made_up("4711", None);
    let before = start()
        .with_self_caller(me.clone())
        .with_serving(&serving());
    assert_eq!(before.self_caller(), Some(&me));
    let after = start()
        .with_serving(&serving())
        .with_self_caller(me.clone());
    assert_eq!(after.self_caller(), Some(&me));
}

/// It is a caller and no right: the actor object still decides.
#[test]
fn it_makes_nobody_a_person() {
    let start = Start::new(unused_data(), AllBots).with_self_caller(own());
    let ports = start.ports_with(FixedPerson(person(ALICE)));
    let seat = ports.seat(&own(), None).expect("a seat");
    assert_eq!(seat.context().actor(), Actor::Bot);
}

#[test]
fn every_linked_module_gets_the_user_the_root_named() {
    let (a, seen_a) = source();
    let (b, seen_b) = maker("b", &["a"]);
    let root = composition().as_os_user(fs_kernel_way::Caller::made_up("4711", None));
    drop(hold_linked(root, registry(vec![a, b])).unwrap());
    let me = Some(Caller::made_up("4711", None));
    assert_eq!(*seen_a.self_caller.lock().unwrap(), me);
    assert_eq!(*seen_b.self_caller.lock().unwrap(), me);
}

/// The word `in-process` of the connections is no user: a root that does not say who runs it hands in nothing.
#[test]
fn a_linked_root_that_names_no_user_hands_in_none() {
    let (a, seen_a) = source();
    let (b, seen_b) = maker("b", &["a"]);
    drop(hold_linked(composition(), registry(vec![a, b])).unwrap());
    assert_eq!(seen_a.makes.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(*seen_a.self_caller.lock().unwrap(), None);
    assert_eq!(*seen_b.self_caller.lock().unwrap(), None);
}

/// A private data folder for a test that never opens it.
fn unused_data() -> fs_kernel_trusted_path::PrivateDataDir {
    fs_kernel_trusted_path::PrivateDataDir::prepare(
        tempfile::tempdir().unwrap().path(),
        &fs_rpc::host_folder_check(),
    )
    .unwrap()
}
