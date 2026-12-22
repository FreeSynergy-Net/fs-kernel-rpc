//! `PeerProcess::terminate` checks and ends through the ONE handle. Real child processes; Windows only. Pattern: Test.

use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use super::peer_end::{EndRefused, PeerExpectation};
use super::peer_process::{PeerProcess, open_process};
use super::sid::{Sid, me};
use crate::process::ProcessId;

fn sleeper() -> Child {
    Command::new("ping")
        .args(["-n", "60", "127.0.0.1"])
        .stdout(Stdio::null())
        .spawn()
        .unwrap()
}

fn peer_of(child: &Child) -> PeerProcess {
    let pid = ProcessId::new(child.id()).unwrap();
    PeerProcess::from_handle(pid, open_process(pid).unwrap()).unwrap()
}

fn is_alive(child: &mut Child) -> bool {
    child.try_wait().unwrap().is_none()
}

fn ended_within(child: &mut Child, limit: Duration) -> bool {
    let began = Instant::now();
    while began.elapsed() < limit {
        if !is_alive(child) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

fn right_for(peer: &PeerProcess) -> PeerExpectation {
    PeerExpectation::new(me().unwrap().user.clone(), peer.image().clone())
}

#[test]
fn the_right_owner_and_program_file_end_the_process() {
    let mut child = sleeper();
    let peer = peer_of(&child);
    let ended = peer.terminate(&right_for(&peer_of(&child))).unwrap();
    assert_eq!(ended.pid().number(), child.id());
    assert!(ended_within(&mut child, Duration::from_secs(10)));
}

#[test]
fn another_owner_is_refused_and_the_process_lives() {
    let mut child = sleeper();
    let peer = peer_of(&child);
    let wrong = PeerExpectation::new(Sid::from_text("S-1-1-0").unwrap(), peer.image().clone());
    assert!(matches!(
        peer.terminate(&wrong),
        Err(EndRefused::OtherOwner)
    ));
    std::thread::sleep(Duration::from_millis(300));
    assert!(is_alive(&mut child));
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn another_program_file_is_refused_and_the_process_lives() {
    let mut child = sleeper();
    let peer = peer_of(&child);
    // The test program itself is a same-user process with another exe.
    let me_pid = ProcessId::new(std::process::id()).unwrap();
    let other = PeerProcess::from_handle(me_pid, open_process(me_pid).unwrap()).unwrap();
    let wrong = PeerExpectation::new(me().unwrap().user.clone(), other.image().clone());
    assert!(matches!(
        peer.terminate(&wrong),
        Err(EndRefused::OtherImage)
    ));
    std::thread::sleep(Duration::from_millis(300));
    assert!(is_alive(&mut child));
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn the_calling_process_is_never_ended() {
    let me_pid = ProcessId::new(std::process::id()).unwrap();
    let own = PeerProcess::from_handle(me_pid, open_process(me_pid).unwrap()).unwrap();
    let right = right_for(&own);
    assert!(matches!(
        own.terminate(&right),
        Err(EndRefused::ThisProcess)
    ));
}

#[test]
fn the_process_of_the_handle_is_ended_not_the_one_of_the_number() {
    // Two children of the same program. The shown number is A's, the handle is B's: B must die, A must live. A terminate that
    // opened the process again by the number would end A.
    let (mut a, mut b) = (sleeper(), sleeper());
    let shown = ProcessId::new(a.id()).unwrap();
    let b_pid = ProcessId::new(b.id()).unwrap();
    let peer = PeerProcess::from_handle(shown, open_process(b_pid).unwrap()).unwrap();
    let right = right_for(&peer);
    peer.terminate(&right).unwrap();
    assert!(ended_within(&mut b, Duration::from_secs(10)));
    std::thread::sleep(Duration::from_millis(300));
    assert!(is_alive(&mut a));
    let _ = a.kill();
    let _ = a.wait();
}
