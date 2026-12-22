//! The caller of each connection, with made-up streams (the other user cannot be run in a test without root).
//! Pattern: Test double (a fake `CallerSource`) + Mutant-proof (each rule has a test that fails without it).
use std::io;

use capnp_rpc::new_client;
use fs_kernel_interfaces::tasks_capnp::tasks;

use super::{PerConnection, bootstrap_for, own_user_id};
use fs_kernel_way::{Caller, CallerError, CallerSource};

struct Fake(Result<Caller, io::ErrorKind>);

impl CallerSource for Fake {
    fn caller(&self) -> Result<Caller, CallerError> {
        self.0
            .clone()
            .map_err(|k| CallerError::Credentials(io::Error::from(k)))
    }
}

/// A caller of THIS user (the door serves nobody else) that the system names `name`.
fn me_as(name: &str) -> Fake {
    Fake(Ok(Caller::made_up(
        own_user_id().expect("this system knows its user"),
        Some(name.to_owned()),
    )))
}

/// A caller that is not this user: the made-up id can never be the one of the process.
fn another() -> Fake {
    Fake(Ok(Caller::made_up("4000000001", Some("other".into()))))
}

struct Nothing;
impl tasks::Server for Nothing {}

#[derive(Default)]
struct Log {
    callers: Vec<Caller>,
    refused: Vec<&'static str>,
}

impl PerConnection for Log {
    fn bootstrap(&mut self, caller: &Caller) -> capnp::capability::Client {
        self.callers.push(caller.clone());
        let c: tasks::Client = new_client(Nothing);
        c.client
    }
    fn refused(&mut self, why: &CallerError) {
        self.refused.push(why.code());
    }
}

#[test]
fn each_connection_is_asked_anew_and_gets_its_own_caller() {
    let mut log = Log::default();
    for name in ["one", "two", "one"] {
        assert!(bootstrap_for(&me_as(name), &mut log).is_some());
    }
    let names: Vec<Option<&str>> = log.callers.iter().map(Caller::name).collect();
    assert_eq!(names, [Some("one"), Some("two"), Some("one")]);
    // Another user is refused at the door, whatever asked before (the floor of B2).
    assert!(bootstrap_for(&another(), &mut log).is_none());
    assert_eq!(log.callers.len(), 3);
    assert_eq!(log.refused, ["caller-credentials"]);
}

#[test]
fn a_caller_the_system_does_not_tell_is_refused_with_a_code_and_gets_nothing() {
    let mut log = Log::default();
    let bad = Fake(Err(io::ErrorKind::PermissionDenied));
    assert!(bootstrap_for(&bad, &mut log).is_none());
    assert_eq!(log.callers.len(), 0);
    assert_eq!(log.refused, ["caller-credentials"]);
    // The next connection is not poisoned by it.
    assert!(bootstrap_for(&me_as("me"), &mut log).is_some());
    assert_eq!(log.callers.len(), 1);
}

#[test]
fn the_error_says_its_code_and_no_text_of_the_system() {
    let e = CallerError::Credentials(io::Error::from(io::ErrorKind::PermissionDenied));
    assert_eq!(e.code(), "caller-credentials");
    assert!(e.to_string().starts_with("caller-credentials"));
}

/// A caller made by hand (a fake, a program's own use) has no pid: only the system's measurement on a connection gives one.
#[test]
fn a_made_up_caller_has_no_pid() {
    assert_eq!(Caller::made_up("1000", None).pid(), None);
    assert_eq!(me_as("me").caller().unwrap().pid(), None);
}

/// No image is proven for a caller made by hand, nor for one read from a Unix socket: "unknown" (fail closed), never a guess.
#[test]
fn a_made_up_caller_has_no_proven_peer_image() {
    assert_eq!(Caller::made_up("1000", None).peer_image(), None);
    assert_eq!(me_as("me").caller().unwrap().peer_image(), None);
}

/// One source of the fact "who runs this process": the door's `own_user_id` is the id of `own_caller`, and a connection of a
/// module inside its door (`Caller::in_process`) is never that id.
#[test]
fn own_user_id_is_the_id_of_the_own_caller() {
    let own = fs_kernel_way::own_caller();
    assert_eq!(own_user_id(), own.as_ref().map(|c| c.id().to_owned()));
    if let Some(me) = own {
        assert_ne!(me.id(), Caller::in_process().id());
    }
}
