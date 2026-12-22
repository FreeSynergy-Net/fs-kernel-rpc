//! T8 "signal 0" and T9 "--sample opens no data folder". Alone in its file: the signal goes to this whole process.
//! A hang is red, not endless: a watchdog thread ends the process with 101 after 30 s.
#![cfg(unix)] // signals sent with `kill`

mod support;

use std::ffi::OsStr;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_interfaces::owner::{LocalOwner, OwnerProblem};
use fs_kernel_service_shell::{Words, serve};
use fs_kernel_types::PersonRef;
use rustix::process::{Signal, getpid, kill_process};
use support::{ME, Me, Start};

/// A source that must not be asked.
struct Untouched;

impl LocalOwner for Untouched {
    fn owner(&self) -> Result<PersonRef, OwnerProblem> {
        panic!("a sample asked for the owner")
    }
}

/// Serve until the socket is there and the start was asked, then SIGTERM.
fn until_sigterm(
    start: &Start,
    extra: &[&str],
    socket: &Path,
    data: &Path,
    owner: &dyn LocalOwner,
) {
    let mut words: Vec<&OsStr> = vec![
        "--socket".as_ref(),
        socket.as_os_str(),
        "--data".as_ref(),
        data.as_os_str(),
    ];
    words.extend(extra.iter().map(OsStr::new));
    let there = socket.to_owned();
    let stop = std::thread::spawn(move || {
        while std::os::unix::net::UnixStream::connect(&there).is_err() {
            std::thread::sleep(Duration::from_millis(20));
        }
        std::thread::sleep(Duration::from_millis(200));
        kill_process(getpid(), Signal::TERM).unwrap();
    });
    let mut err = Vec::new();
    let got = serve(start, words.into_iter().collect::<Words>(), owner, &mut err);
    stop.join().unwrap();
    assert_eq!(
        format!("{got:?}"),
        format!("{:?}", ExitCode::SUCCESS),
        "{}",
        String::from_utf8_lossy(&err)
    );
    assert!(!socket.exists(), "the socket stayed behind");
}

#[test]
fn a_signal_ends_with_0_and_only_the_real_start_opens_the_data_folder() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(30));
        eprintln!("watchdog: the test hangs");
        std::process::exit(101);
    });
    let dir = tempfile::tempdir().unwrap();
    let (socket, data) = (dir.path().join("s"), dir.path().join("data"));

    let sample = Start::default();
    until_sigterm(&sample, &["--sample"], &socket, &data, &Untouched);
    assert_eq!(*sample.0.borrow(), vec![None]);
    assert!(!data.exists(), "a sample made the data folder");

    let real = Start::default();
    until_sigterm(&real, &[], &socket, &data, &Me);
    assert!(data.is_dir());
    let opened = Some((data.canonicalize().unwrap(), person(ME)));
    assert_eq!(*real.0.borrow(), vec![opened]);
}
