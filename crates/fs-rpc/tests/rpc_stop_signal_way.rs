//! The stop request of a run is the one its WAY gives, never one the door registers on its own.
//!
//! Pattern: Test double (a way whose stop request is already there, wrapped around the OS way). Hand mutants (killed here): the
//! door registers its own signals (the run waits for ever: the watchdog reports it); the way's registration error is dropped
//! (a way with no stop request still serves).
#![cfg(unix)]

mod reach_support;
use std::io;
use std::sync::Arc;
use std::time::Duration;

use fs_kernel_way::{Link, Listener, StopSignal, Way, WayAddress};
use fs_rpc::Reach;
use futures::future::LocalBoxFuture;
use reach_support::os_way;

/// A stop request that is there at once, or none at all.
struct Now(bool);

impl StopSignal for Now {
    fn register(&self) -> io::Result<LocalBoxFuture<'static, ()>> {
        if self.0 {
            Ok(Box::pin(async {}))
        } else {
            Err(io::ErrorKind::Unsupported.into())
        }
    }
}

struct Stopping(Now);

impl Way for Stopping {
    fn address(&self, p: &fs_kernel_types::ProviderName) -> Option<WayAddress> {
        os_way().address(p)
    }

    fn stop_signal(&self) -> &dyn StopSignal {
        &self.0
    }

    fn listen(&self, at: &WayAddress) -> LocalBoxFuture<'_, io::Result<Box<dyn Listener>>> {
        let at = at.clone();
        Box::pin(async move { os_way().listen(&at).await })
    }

    fn connect(&self, at: &WayAddress) -> LocalBoxFuture<'_, io::Result<Box<dyn Link>>> {
        let at = at.clone();
        Box::pin(async move { os_way().connect(&at).await })
    }
}

fn run_with(stop: bool) -> io::Result<()> {
    let dir = tempfile::tempdir().unwrap();
    let reach = Reach::named(
        Arc::new(Stopping(Now(stop))),
        &dir.path().join("s.sock").to_string_lossy(),
    );
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let ended = fs_rpc::run_until_signal(&reach, || async {
            std::future::pending::<io::Result<capnp::capability::Client>>().await
        });
        let _ = tell.send(ended);
        drop(dir);
    });
    told.recv_timeout(Duration::from_secs(10))
        .expect("the run ended: the stop request of the way was asked")
}

#[test]
fn the_run_ends_at_the_stop_request_its_way_gives() {
    run_with(true).expect("a clean end");
}

#[test]
fn a_way_with_no_stop_request_does_not_serve() {
    let refused = run_with(false).expect_err("the run needs a stop request");
    assert_eq!(refused.kind(), io::ErrorKind::Unsupported);
}
