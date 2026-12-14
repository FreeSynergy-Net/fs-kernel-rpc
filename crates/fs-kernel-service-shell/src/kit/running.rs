//! A service under test: `serve_late` on its own thread, a temporary socket and data folder, and a client side to call it.
//!
//! Pattern: Test double harness (Fixture with teardown in `Drop`).

use std::future::Future;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use fs_rpc::{Serving, Stop};

use super::scripted_owner::ScriptedOwner;
use crate::serve_late::serve_late_with;
use crate::{AskEvery, DoorStart, Words};

/// The window of the rows: a few milliseconds, so many windows pass in a short test.
pub(crate) const WINDOW: Duration = Duration::from_millis(20);

/// What the service wrote on its error output.
struct Sink(Arc<Mutex<Vec<u8>>>);

impl Write for Sink {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().expect("log").extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(crate) struct Running {
    pub(crate) socket: PathBuf,
    pub(crate) data: PathBuf,
    pub(crate) owner: ScriptedOwner,
    log: Arc<Mutex<Vec<u8>>>,
    stop: Stop,
    join: Option<JoinHandle<ExitCode>>,
    _dir: tempfile::TempDir,
}

impl Running {
    /// Start `start` with `owner` and the words `extra` (for example `--sample`).
    pub(crate) fn start<S: DoorStart + Clone + Send + 'static>(
        start: &S,
        owner: ScriptedOwner,
        extra: &[&str],
    ) -> Self {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (socket, data) = (dir.path().join("s"), dir.path().join("data"));
        let words: Words = ["--socket".into(), socket.clone().into_os_string()]
            .into_iter()
            .chain(["--data".into(), data.clone().into_os_string()])
            .chain(extra.iter().map(Into::into))
            .collect();
        let serving = Serving::new(start.identity()).with_heartbeat();
        let stop = serving.stop.clone();
        let log = Arc::new(Mutex::new(Vec::new()));
        let (own, sink, start) = (owner.clone(), Sink(log.clone()), start.clone());
        let join = std::thread::spawn(move || {
            let every = AskEvery::new(WINDOW, Some(WINDOW));
            serve_late_with(start, words, own, sink, serving, every)
        });
        Self {
            socket,
            data,
            owner,
            log,
            stop,
            join: Some(join),
            _dir: dir,
        }
    }

    /// What the service wrote on its error output so far.
    pub(crate) fn log(&self) -> String {
        String::from_utf8_lossy(&self.log.lock().expect("log")).into_owned()
    }

    /// Whether the service is still serving (its thread did not end).
    pub(crate) fn serving(&self) -> bool {
        self.join.as_ref().is_some_and(|j| !j.is_finished())
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.request();
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

/// Run `f` on a thread of its own with a `LocalSet` (the client side of the rows).
pub(crate) fn block<F: Future>(f: F) -> F::Output {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime");
    tokio::task::LocalSet::new().block_on(&rt, f)
}

/// Wait until `what` holds, at most ten seconds; the row `row` fails otherwise.
pub(crate) async fn until(row: &str, what: &str, mut holds: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !holds() {
        assert!(
            Instant::now() < end,
            "{row}: waited for {what}, it never came"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}
