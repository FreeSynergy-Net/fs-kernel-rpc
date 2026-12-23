//! The place of the heartbeat is made BY THE WAY (`Way::companion`), never built from the text of the address by the caller.
//!
//! Pattern: Test double (a way that wraps the OS way and says where the heartbeat is, or that says there is none) + real sockets.
//! Mutants (each turns its test red): M1 the server opens `<socket>.beat` whatever the way says:
//! `the_heartbeat_sits_where_the_way_says`; M2 the client asks `<socket>.beat` whatever the way says: the same test; M3 a way with
//! no second place still gets a heartbeat (a fallback path is built): `a_way_without_a_second_place_has_no_heartbeat`.
#![cfg(unix)]

mod reach_support;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use fs_kernel_types::ProviderName;
use fs_kernel_way::{CompanionPart, Link, Listener, Way, WayAddress};
use fs_rpc::{Beat, Heartbeat, Reach, ask_beat};
use futures::future::LocalBoxFuture;
use reach_support::os_way;

/// The OS way, except for the place of the heartbeat: `place` (`None`: there is none).
struct Placed {
    place: Option<PathBuf>,
}

impl Way for Placed {
    fn address(&self, program: &ProviderName) -> Option<WayAddress> {
        os_way().address(program)
    }

    fn companion(&self, _: &WayAddress, _: CompanionPart) -> Option<WayAddress> {
        self.place
            .as_ref()
            .map(|p| WayAddress::of_way(p.to_string_lossy()))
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

fn reach(dir: &std::path::Path, place: Option<PathBuf>) -> Reach {
    Reach::named(
        Arc::new(Placed { place }),
        &dir.join("p.sock").to_string_lossy(),
    )
}

fn block_on<T>(f: impl std::future::Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(f)
}

#[test]
fn the_heartbeat_sits_where_the_way_says() {
    let dir = tempfile::tempdir().unwrap();
    let place = dir.path().join("elsewhere.hb");
    let at = reach(dir.path(), Some(place.clone()));
    let _hb = Heartbeat::start(&at).unwrap();
    assert!(
        place.exists(),
        "the heartbeat is not at the place of the way"
    );
    assert!(
        !dir.path().join("p.sock.beat").exists() && !dir.path().join("p.beat").exists(),
        "a path was built from the socket"
    );
    let pulse = block_on(ask_beat(&at, Duration::from_secs(2))).unwrap();
    assert_eq!(pulse.beat, Beat::Alive);
}

#[test]
fn a_way_without_a_second_place_has_no_heartbeat() {
    let dir = tempfile::tempdir().unwrap();
    let at = reach(dir.path(), None);
    let started = Heartbeat::start(&at).err().expect("no heartbeat");
    assert_eq!(started.kind(), io::ErrorKind::Unsupported);
    assert!(block_on(ask_beat(&at, Duration::from_secs(1))).is_err());
}
