//! `Serving::with_heartbeat` and `Beating`: the sign of life of a service, started after the bind and before `open`, ticked by the
//! loop that serves, gone with the serving. Platform neutral (a socket on Unix, a pipe on Windows); the end of a run is by the idle time,
//! so no test here touches the global stop request.
//!
//! Pattern: Test (real socket, real heartbeat, short real times). Mutants (each turns a test red): M1 the ticker is removed from
//! `Beating::start`: `a_loop_that_serves_ticks_and_a_loop_that_stands_still_does_not`; M2 the start in `run_until_signal_serving` is moved
//! after `open`: `with_the_option_the_heartbeat_answers_alive_before_open_ends`.

mod reach_support;
mod typed_support;
use reach_support::at;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

use capnp_rpc::new_client;
use fs_kernel_interfaces::common_capnp::blob;
use fs_rpc::{
    Beat, BeatError, Beating, ServerIdentity, Serving, Shared, ask_beat, run_until_signal_serving,
};

const LIMIT: Duration = Duration::from_secs(2);

#[cfg(unix)]
fn place(_test: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("h.sock");
    (dir, path)
}

#[cfg(windows)]
fn place(test: &str) -> ((), PathBuf) {
    (
        (),
        format!(
            r"\\.\pipe\freesynergy-test-heartbeat-{}-{test}",
            std::process::id()
        )
        .into(),
    )
}

/// A service that ends after the idle time; `open` asks the heartbeat once and keeps the answer.
fn serve_asking(socket: &std::path::Path, serving: Serving) -> Result<Beat, BeatError> {
    let answer = std::rc::Rc::new(std::cell::RefCell::new(None));
    let put = answer.clone();
    let socket_owned = socket.to_path_buf();
    run_until_signal_serving(
        &at(socket),
        serving.with_idle_timeout(Duration::from_millis(300)),
        move || async move {
            *put.borrow_mut() = Some(ask_beat(&at(&socket_owned), LIMIT).await.map(|p| p.beat));
            let root: blob::Client = new_client(NoBlob);
            Ok::<Shared, io::Error>(Shared(root.client))
        },
    )
    .unwrap();
    answer.borrow_mut().take().expect("open ran")
}

struct NoBlob;
impl blob::Server for NoBlob {}

#[test]
fn with_the_option_the_heartbeat_answers_alive_before_open_ends() {
    let (_dir, path) = place("alive");
    let beat = serve_asking(
        &path,
        Serving::new(ServerIdentity::default()).with_heartbeat(),
    );
    assert_eq!(beat.unwrap(), Beat::Alive);
}

#[test]
fn without_the_option_there_is_no_heartbeat() {
    let (_dir, path) = place("none");
    let beat = serve_asking(&path, Serving::new(ServerIdentity::default()));
    assert!(beat.is_err(), "a heartbeat answered without the option");
}

#[test]
fn the_heartbeat_is_gone_when_the_serving_ends() {
    let (_dir, path) = place("gone");
    serve_asking(
        &path,
        Serving::new(ServerIdentity::default()).with_heartbeat(),
    )
    .unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let after = rt.block_on(ask_beat(&at(&path), LIMIT));
    assert!(after.is_err(), "the heartbeat outlived the serving");
}

#[test]
fn a_loop_that_serves_ticks_and_a_loop_that_stands_still_does_not() {
    let (_dir, path) = place("tick");
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    tokio::task::LocalSet::new().block_on(&rt, async {
        let beating = Beating::start(&at(&path)).unwrap();
        tokio::time::sleep(Duration::from_millis(2300)).await;
        let healthy = ask_beat(&at(&path), LIMIT).await.unwrap();
        assert!(
            healthy.tick_age.unwrap() < Duration::from_millis(1500),
            "{healthy:?}"
        );
        // The loop stands still (blocked, not awaiting): the heartbeat thread still answers, the age grows.
        // A thread asks while this one is blocked, so the ticker cannot run before the answer.
        let asker = {
            let path = path.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(1300));
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap();
                rt.block_on(ask_beat(&at(&path), LIMIT)).unwrap()
            })
        };
        std::thread::sleep(Duration::from_millis(1800));
        let stuck = asker.join().unwrap();
        assert_eq!(stuck.beat, Beat::Alive);
        assert!(
            stuck.tick_age.unwrap() >= Duration::from_secs(1),
            "{stuck:?}"
        );
        beating.heart().busy("x", 1);
    });
}

/// On Windows the heartbeat is a pipe of its own next to the pipe of the service.
#[cfg(windows)]
#[test]
fn on_windows_the_heartbeat_answers_on_the_pipe_with_beat_appended() {
    let (_dir, path) = place("pipe");
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    tokio::task::LocalSet::new().block_on(&rt, async {
        let beating = Beating::start(&at(&path)).unwrap();
        assert!(
            beating
                .heart()
                .path()
                .to_string_lossy()
                .starts_with(r"\\.\pipe\")
        );
        assert!(beating.heart().path().to_string_lossy().ends_with(".beat"));
        assert_eq!(ask_beat(&at(&path), LIMIT).await.unwrap().beat, Beat::Alive);
    });
}
