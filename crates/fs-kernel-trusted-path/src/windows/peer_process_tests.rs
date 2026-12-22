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

// ---- N1: the proof that the opened process is the peer the pipe named. The pipe is asked through a closure, so a test can
// ---- play a pipe whose answer changes, or whose first answer is a process that began only after the question.

use std::cell::Cell;
use std::ptr::null_mut;

use super::peer_process::{LOOK_AND_END, LOOK_ONLY};
use crate::proof::PeerNotProven;

fn refusal(result: std::io::Result<PeerProcess>) -> Option<PeerNotProven> {
    PeerNotProven::in_error(&result.err()?).copied()
}

fn sleeper() -> std::process::Child {
    Command::new("ping")
        .args(["-n", "30", "127.0.0.1"])
        .stdout(Stdio::null())
        .spawn()
        .unwrap()
}

fn end(mut child: std::process::Child) {
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn a_peer_that_the_pipe_names_twice_is_proven() {
    let pid = std::process::id();
    let peer = PeerProcess::identify(null_mut(), |_| Ok(pid), LOOK_AND_END, None).unwrap();
    assert_eq!(peer.pid().number(), pid);
}

#[test]
fn a_number_taken_over_after_the_question_is_refused() {
    // The first answer is a process that begins only AFTER the clock was read for the question: a reused number.
    let child = Cell::new(None);
    let given = Cell::new(0_u32);
    let result = PeerProcess::identify(
        null_mut(),
        |_| {
            if given.get() != 0 {
                return Ok(given.get());
            }
            // Let the clock of the question move on, so the new process surely begins after it.
            std::thread::sleep(std::time::Duration::from_millis(100));
            let started = sleeper();
            let id = started.id();
            given.set(id);
            child.set(Some(started));
            Ok(id)
        },
        LOOK_AND_END,
        None,
    );
    assert_eq!(refusal(result), Some(PeerNotProven::BeganLater));
    end(child.take().unwrap());
}

#[test]
fn a_pipe_that_names_another_number_the_second_time_is_refused() {
    let child = sleeper();
    let (first, second) = (child.id(), std::process::id());
    let asked = Cell::new(0_u32);
    let result = PeerProcess::identify(
        null_mut(),
        |_| {
            asked.set(asked.get() + 1);
            Ok(if asked.get() == 1 { first } else { second })
        },
        LOOK_AND_END,
        None,
    );
    assert_eq!(refusal(result), Some(PeerNotProven::PipeChanged));
    end(child);
}

#[test]
fn a_pipe_that_cannot_be_asked_the_second_time_is_refused() {
    let pid = std::process::id();
    let asked = Cell::new(0_u32);
    let result = PeerProcess::identify(
        null_mut(),
        |_| {
            asked.set(asked.get() + 1);
            if asked.get() == 1 {
                Ok(pid)
            } else {
                Err(std::io::Error::from(std::io::ErrorKind::BrokenPipe))
            }
        },
        LOOK_AND_END,
        None,
    );
    assert_eq!(refusal(result), Some(PeerNotProven::PipeChanged));
}

#[test]
fn a_process_that_has_ended_but_is_still_held_is_refused() {
    // Its handle is still ours, so the number can still be opened; the process is gone.
    let mut child = Command::new("cmd")
        .args(["/c", "exit", "0"])
        .spawn()
        .unwrap();
    let id = child.id();
    child.wait().unwrap();
    let result = PeerProcess::identify(null_mut(), |_| Ok(id), LOOK_AND_END, None);
    assert_eq!(refusal(result), Some(PeerNotProven::Ended));
}

#[test]
fn a_judge_only_object_reads_the_facts_but_cannot_end_the_process() {
    use super::peer_end::PeerExpectation;
    let child = sleeper();
    let id = child.id();
    let peer = PeerProcess::identify(null_mut(), |_| Ok(id), LOOK_ONLY, None).unwrap();
    assert!(peer.runs_as(&me().unwrap().user));
    let expected = PeerExpectation::new(me().unwrap().user.clone(), peer.image().clone());
    // The system refuses: the handle has no right to end the process. It is still running.
    assert!(peer.terminate(&expected).is_err());
    let mut child = child;
    assert!(child.try_wait().unwrap().is_none());
    end(child);
}

// ---- The accept moment of a server (vault G3): a process that began after the accept cannot be the client.

use crate::proof::ConnectedAt;

fn pause() {
    // More than the system's tick, so the clocks and the start times are told apart.
    std::thread::sleep(std::time::Duration::from_millis(100));
}

#[test]
fn a_process_that_began_after_the_accept_is_refused_though_before_the_question() {
    let accepted = ConnectedAt::now();
    pause();
    // Takes the number only after the accept, but well BEFORE the first question below.
    let child = sleeper();
    let id = child.id();
    pause();
    let result = PeerProcess::identify(null_mut(), |_| Ok(id), LOOK_AND_END, Some(accepted));
    assert_eq!(refusal(result), Some(PeerNotProven::BeganLater));
    // Without the accept moment the same peer is proven, as before.
    let result = PeerProcess::identify(null_mut(), |_| Ok(id), LOOK_AND_END, None);
    assert_eq!(result.map(|p| p.pid().number()).ok(), Some(id));
    end(child);
}

#[test]
fn a_process_that_began_before_the_accept_is_proven() {
    let child = sleeper();
    let id = child.id();
    pause();
    let accepted = ConnectedAt::now();
    pause();
    let peer = PeerProcess::identify(null_mut(), |_| Ok(id), LOOK_ONLY, Some(accepted)).unwrap();
    assert_eq!(peer.pid().number(), id);
    end(child);
}
