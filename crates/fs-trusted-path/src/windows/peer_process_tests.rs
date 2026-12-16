//! `PeerProcess` reads everything from the ONE handle it holds. Pattern: Test.

use std::process::{Command, Stdio};

use super::peer_process::{PeerProcess, open_process};
use super::sid::{Sid, me};
use crate::process::ProcessId;

fn me_pid() -> ProcessId {
    ProcessId::new(std::process::id()).unwrap()
}

#[test]
fn the_facts_come_from_the_handle_not_from_the_number() {
    // A child that lives for a while; its pid is what is SHOWN, the handle is the test process's own.
    let mut child = Command::new("ping")
        .args(["-n", "30", "127.0.0.1"])
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let shown = ProcessId::new(child.id()).unwrap();
    let peer = PeerProcess::from_handle(shown, open_process(me_pid()).unwrap()).unwrap();
    let _ = child.kill();
    let _ = child.wait();
    // Image path of the handle (this test program), not of `ping`: a second OpenProcess by the number would say `ping.exe`.
    let exe = std::env::current_exe().unwrap();
    assert_eq!(
        peer.image()
            .as_path()
            .file_name()
            .map(std::ffi::OsStr::to_ascii_lowercase),
        exe.file_name().map(std::ffi::OsStr::to_ascii_lowercase)
    );
    assert_eq!(peer.pid(), shown);
}

#[test]
fn the_owner_is_read_and_decides() {
    let peer = PeerProcess::from_handle(me_pid(), open_process(me_pid()).unwrap()).unwrap();
    assert!(peer.runs_as(&me().unwrap().user));
    // Everyone (S-1-1-0) is never the owner of a process: a skipped check would say yes.
    assert!(!peer.runs_as(&Sid::from_text("S-1-1-0").unwrap()));
    assert!(peer.owner().equals(&me().unwrap().user));
}

#[test]
fn a_process_that_cannot_be_opened_gives_no_object() {
    // The idle process cannot be opened for a query by an ordinary caller; and an id that is not in use is not found.
    let none = open_process(ProcessId::new(u32::MAX - 3).unwrap());
    assert!(none.is_err());
}
