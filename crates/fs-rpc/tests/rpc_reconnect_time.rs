//! Reconnecting, the time side: the pause grows to a ceiling, the defaults are the plan of the self update, and the loop waits
//! and measures only through its time ports. The rest of the reconnect tests are in `rpc_reconnect.rs`.
//!
//! Pattern: same as `rpc_reconnect.rs` (test server in this process, a recorder, an outer limit on every test).
//! Mutants: M4 the backoff has no ceiling: `the_pause_grows_to_a_ceiling_and_starts_again`.
#![cfg(unix)]

use std::io;
use std::time::{Duration, Instant};

use fs_kernel_interfaces::common_capnp::blob;
use fs_rpc::{
    Backoff, Expected, ReconnectEnd, ReconnectPlan, ReconnectPorts, ReconnectTimes, keep_connected,
};

mod handshake_support;
mod reach_support;
mod reconnect_support;
use handshake_support::*;
use reach_support::at;
use reconnect_support::*;

#[test]
fn the_pause_grows_to_a_ceiling_and_starts_again() {
    let s = Duration::from_secs;
    let mut backoff = Backoff::new(&[s(1), s(2), s(5)]);
    let first: Vec<_> = (0..5).map(|_| backoff.next_pause()).collect();
    assert_eq!(first, [s(1), s(2), s(5), s(5), s(5)]);
    for _ in 0..1000 {
        assert!(backoff.next_pause() <= s(5), "the ceiling");
    }
    backoff.reset();
    assert_eq!(backoff.next_pause(), s(1));
    assert_eq!(
        Backoff::new(&[]).next_pause(),
        s(1),
        "an empty list is one second"
    );
}

#[test]
fn the_defaults_are_the_plan_of_the_self_update() {
    let t = ReconnectTimes::default();
    let s = Duration::from_secs;
    assert_eq!(t.backoff, [s(1), s(2), s(5)]);
    assert_eq!(t.give_up, s(30));
    assert!(
        t.attempt <= s(10) && t.ping_limit <= s(5),
        "every step has a limit"
    );
}

/// A timer that never waits and a clock that moves only when the timer is asked: the loop's time is entirely the port's.
struct Stepped {
    now: std::sync::atomic::AtomicU64,
    asked: std::sync::Mutex<Vec<Duration>>,
}
impl fs_rpc::Timer for Stepped {
    fn sleep(&self, span: Duration) -> futures::future::LocalBoxFuture<'static, ()> {
        self.asked.lock().unwrap().push(span);
        self.now.fetch_add(
            u64::try_from(span.as_millis()).unwrap(),
            std::sync::atomic::Ordering::SeqCst,
        );
        Box::pin(std::future::ready(()))
    }
}
struct SteppedClock(std::sync::Arc<Stepped>);
impl fs_kernel_types::Monotonic for SteppedClock {
    fn elapsed(&self) -> Duration {
        Duration::from_millis(self.0.now.load(std::sync::atomic::Ordering::SeqCst))
    }
}

#[test]
fn the_loop_waits_and_measures_only_through_its_time_ports() {
    let _limit = watchdog(60);
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("none.sock");
    let starter = || -> io::Result<()> { Err(io::Error::other("no server can be started here")) };
    let stepped = std::sync::Arc::new(Stepped {
        now: std::sync::atomic::AtomicU64::new(0),
        asked: std::sync::Mutex::new(Vec::new()),
    });
    let ports = ReconnectPorts {
        timer: stepped.clone(),
        monotonic: std::sync::Arc::new(SteppedClock(stepped.clone())),
    };
    let rt = runtime();
    tokio::task::LocalSet::new().block_on(&rt, async {
        let recorder = Recorder::default();
        let began = Instant::now();
        // 10 000 s of give-up: only a loop that waits through the port can end before the watchdog.
        let end = keep_connected::<blob::Client>(
            &at(&socket),
            &Expected::new("0.0.3"),
            &starter,
            &ReconnectPlan {
                times: quick(10_000_000),
                ports,
            },
            &recorder,
            &recorder,
            std::future::pending(),
        )
        .await;
        assert!(matches!(end, ReconnectEnd::GaveUp(_)));
        assert!(
            began.elapsed() < Duration::from_secs(20),
            "real time was spent"
        );
    });
    let asked = stepped.asked.lock().unwrap();
    assert!(
        asked.contains(&Duration::from_millis(30)),
        "the backoff pauses went through the port"
    );
    assert!(
        asked.len() > 3,
        "pauses went through the port: {}",
        asked.len()
    );
}
