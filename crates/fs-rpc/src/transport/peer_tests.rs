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
    Fake(Ok(Caller::new(
        own_user_id().expect("this system knows its user"),
        Some(name.to_owned()),
    )))
}

/// A caller that is not this user: the made-up id can never be the one of the process.
fn another() -> Fake {
    Fake(Ok(Caller::new("4000000001", Some("other".into()))))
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

#[cfg(unix)]
#[test]
fn the_name_comes_from_the_entry_with_that_user_id_and_the_first_wins() {
    let passwd = "# c\nroot:x:0:0:r:/root:/bin/sh\nann:x:1000:1000::/h/ann:/bin/sh\nbob:x:1000:1000::/h/bob:/bin/sh\n:x:7:7:::\n";
    let name = |uid| super::passwd_name(passwd, uid);
    assert_eq!(name(0).as_deref(), Some("root"));
    assert_eq!(name(1000).as_deref(), Some("ann"));
    assert_eq!(name(7), None);
    assert_eq!(name(5), None);
    assert_eq!(super::passwd_name("", 0), None);
    // The user id is compared as a whole number: 100 is not 1000.
    assert_eq!(name(100), None);
}

#[test]
fn the_error_says_its_code_and_no_text_of_the_system() {
    let e = CallerError::Credentials(io::Error::from(io::ErrorKind::PermissionDenied));
    assert_eq!(e.code(), "caller-credentials");
    assert!(e.to_string().starts_with("caller-credentials"));
}

/// A stream the kernel cannot give credentials for (a pipe, not a socket): the answer is the error, not a made-up user.
#[cfg(unix)]
#[test]
fn a_real_stream_without_credentials_is_an_error_not_a_default_user() {
    let (reader, _writer) = std::io::pipe().unwrap();
    let std_stream = std::os::unix::net::UnixStream::from(std::os::fd::OwnedFd::from(reader));
    std_stream.set_nonblocking(true).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let _guard = rt.enter();
    let stream =
        super::super::peer_unix::UnixPeer(tokio::net::UnixStream::from_std(std_stream).unwrap());
    let err = stream.caller().unwrap_err();
    assert_eq!(err.code(), "caller-credentials");
    // And a real socket pair says who we are: this user.
    let (a, _b) = tokio::net::UnixStream::pair().unwrap();
    let a = super::super::peer_unix::UnixPeer(a);
    let me = rustix::process::geteuid().as_raw().to_string();
    assert_eq!(a.caller().unwrap().id(), me);
    assert_eq!(a.caller().unwrap().pid(), Some(std::process::id()));
}

/// A caller made by hand (a fake, a program's own use) has no pid: only the system's measurement on a connection gives one.
#[test]
fn a_made_up_caller_has_no_pid() {
    assert_eq!(Caller::new("1000", None).pid(), None);
    assert_eq!(me_as("me").caller().unwrap().pid(), None);
}

/// No image is proven for a caller made by hand, nor for one read from a Unix socket: "unknown" (fail closed), never a guess.
#[test]
fn a_made_up_caller_has_no_proven_peer_image() {
    assert_eq!(Caller::new("1000", None).peer_image(), None);
    assert_eq!(me_as("me").caller().unwrap().peer_image(), None);
}
