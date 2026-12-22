//! `invokeWithBlob` at the door: the same gate as `invoke` BEFORE the first byte, a ceiling and a deadline, the stamp of the initiator.
//!
//! Pattern: Test (in-process, one `LocalSet` per test; a Spy on the served capability, a fake clock for the stalled sender).
#![allow(clippy::unused_async_trait_impl, clippy::result_large_err)]

mod guarded_blob_support;
mod guarded_profile_support;
mod guarded_support;
mod reach_support;
mod typed_support;

use std::time::Duration;

use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::{Actor, Initiator};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_types::Utc;
use fs_kernel_way::Caller;
use fs_rpc::{AiReaderProfile, BlobLimits, DOOR_BLOB_MAX_BYTES, NoPermits, Ports, Shipped};
use guarded_blob_support::{Asked, Sent, Served, send};
use guarded_profile_support::{permit, plain, ports, seat};
use guarded_support::client::{ALICE, connect, run};
use guarded_support::held::Held;
use guarded_support::{CREATE, Notes, Rules, SEAL, SET, UNLISTED};

fn limits(max: u64, secs: u64) -> BlobLimits {
    BlobLimits::new(max, Duration::from_secs(secs)).expect("limits")
}

fn door(permits: &[(&str, fs_kernel_interfaces::object::Permit)]) -> Held<Notes> {
    Held::new(Notes::new(Rules::default()), ports(permits)).with_blob_limits(limits(16, 60))
}

fn untouched(asked: &Asked) -> bool {
    asked.sizes.get() == 0 && asked.reads.get() == 0
}

/// Row 1: bytes are pulled, the module gets them with a stamp of the person; the size of the capability is asked ONCE although the
/// module asked twice (no double read), and the media type the caller claims never decides.
#[test]
fn a_person_creates_with_bytes_and_the_capability_is_asked_once() {
    run(async {
        let g = door(&[]);
        let c = plain(&g, "alice");
        let (served, asked) = Served::of(b"hello blob!");
        let out = send(&c, CREATE, served).await;
        assert!(!out.failed, "{out:?}");
        let blobs = g.core().blobs.borrow();
        assert_eq!(blobs.len(), 1);
        assert_eq!(blobs[0].1, b"hello blob!");
        assert_eq!(blobs[0].0.who().initiator(), Initiator::Person);
        assert_eq!(asked.sizes.get(), 1, "size asked of the capability once");
    });
}

/// Rows 2: a refusal of the gate never touches the capability: undeclared, people-only (for a bot), the profile of a run, the rules.
#[test]
fn a_refused_gate_never_reads_the_blob() {
    run(async {
        let g = door(&[("work", permit(&[SET], 50))]);
        let person_seat = plain(&g, "alice");
        let run_seat = seat(&g, "runalice", "work");
        let cases: [(&form_source::Client, &str, &str, u16); 4] = [
            (&person_seat, "note.nowhere", "undeclared", 404),
            (&run_seat, SEAL, "human-only", 403),
            (&run_seat, CREATE, "profile", 403),
            (&person_seat, UNLISTED, "rules", 403),
        ];
        for (client, command, why, status) in cases {
            let (served, asked) = Served::of(b"never read");
            let out = send(client, command, served).await;
            assert!(out.failed && out.status == status, "{why}: {out:?}");
            assert!(untouched(&asked), "{why}: the blob was touched");
        }
        assert!(g.core().blobs.borrow().is_empty());
    });
}

fn ai_door() -> Held<Notes> {
    let ports = Ports::new(|_: &Caller| Actor::Person, |_: &Caller| Some(person(ALICE)))
        .with_permits(Shipped(
            NoPermits,
            AiReaderProfile::from_lines("note.create\n").expect("a list"),
        ))
        .with_ai_switch(|| true)
        .with_stop_ki(|| false);
    Held::new(Notes::new(Rules::default()), ports).with_blob_limits(limits(16, 60))
}

/// Row 3: an AI seat sends no bytes: a write word is `ai-read-only`, a people-only word is `human-only`; nothing is read.
#[test]
fn an_ai_seat_is_refused_before_any_byte() {
    run(async {
        let mut g = ai_door();
        let wide = connect(&mut g, "alice");
        let mut req = wide.narrow_to_ai_request();
        req.get().set_name("claude-strategy");
        let ai = req
            .send()
            .promise
            .await
            .unwrap()
            .get()
            .unwrap()
            .get_client()
            .unwrap();
        for command in [CREATE, SEAL] {
            let (served, asked) = Served::of(b"never read");
            let out = send(&ai, command, served).await;
            assert!(out.failed && out.status == 403, "{command}: {out:?}");
            assert!(untouched(&asked), "{command}");
        }
        assert!(g.core().blobs.borrow().is_empty());
    });
}

/// Row 4: a declared size above the ceiling is 413 BEFORE the first read; the size was asked once.
#[test]
fn a_declared_size_over_the_ceiling_is_too_large_before_a_read() {
    run(async {
        let g = door(&[]);
        let c = plain(&g, "alice");
        let (served, asked) = Served::of(&[7; 17]);
        let out = send(&c, CREATE, served).await;
        assert!(out.failed && out.status == 413, "{out:?}");
        assert_eq!((asked.sizes.get(), asked.reads.get()), (1, 0));
        assert!(g.core().blobs.borrow().is_empty());
    });
}

/// Row 5: a source that lies (more bytes than it declared, or more than it was asked) is 422, and nothing is kept.
#[test]
fn a_source_that_overruns_its_size_is_rejected() {
    run(async {
        let g = door(&[]);
        let c = plain(&g, "alice");
        let (mut served, _) = Served::of(b"0123456789");
        served.says = Some(4);
        assert_eq!(send(&c, CREATE, served).await.status, 422);
        let (mut greedy, _) = Served::of(b"0123456789");
        greedy.greedy = true;
        assert_eq!(send(&c, CREATE, greedy).await.status, 422);
        assert!(g.core().blobs.borrow().is_empty());
    });
}

/// The fake clock of the sender: the milliseconds the trickling sender has spent.
struct AskedClock(std::sync::Arc<std::sync::atomic::AtomicI64>);

impl fs_kernel_types::Clock for AskedClock {
    fn now(&self) -> Utc {
        Utc::from_millis(self.0.load(std::sync::atomic::Ordering::SeqCst))
    }
}

/// Row 6 (M5): a sender that trickles runs out of the deadline of the fake clock (no real sleep) and is 422.
#[test]
fn a_stalled_sender_runs_out_of_time() {
    run(async {
        let (mut served, asked) = Served::of(&[1; 16]);
        served.tick_ms = 400;
        let clock = asked.clone();
        let g = Held::with_clock(
            Notes::new(Rules::default()),
            ports(&[]),
            std::sync::Arc::new(AskedClock(clock.clock_ms.clone())),
        )
        .with_blob_limits(limits(16, 1));
        let out = send(&plain(&g, "alice"), CREATE, served).await;
        assert!(out.failed && out.status == 422, "{out:?}");
        assert!(
            asked.reads.get() <= 4,
            "stopped early: {}",
            asked.reads.get()
        );
        assert!(g.core().blobs.borrow().is_empty());
    });
}

/// Row 6b (K2): two slow calls that each fit the deadline but not together end at ONE instant (paused tokio time, no real sleep).
#[tokio::test(flavor = "current_thread", start_paused = true)]
async fn two_calls_share_one_deadline() {
    tokio::task::LocalSet::new()
        .run_until(async {
            let g = door(&[]).with_blob_limits(limits(16, 10));
            let (mut served, asked) = Served::of(b"abcd");
            served.delay_ms = 6000;
            let out = send(&plain(&g, "alice"), CREATE, served).await;
            assert!(out.failed && out.status == 422, "{out:?}");
            assert_eq!((asked.sizes.get(), asked.reads.get()), (1, 1));
            assert!(g.core().blobs.borrow().is_empty());
        })
        .await;
}

/// Row 7: a run's stamp is the initiator of its run (a person), with the trail of the run, never anything the caller sent.
#[test]
fn a_run_pulls_with_the_stamp_of_its_initiator() {
    run(async {
        let g = door(&[("work", permit(&[CREATE], 50))]);
        let (served, _) = Served::of(b"by a run");
        let out = send(&seat(&g, "runalice", "work"), CREATE, served).await;
        assert!(!out.failed, "{out:?}");
        let blobs = g.core().blobs.borrow();
        let stamp = &blobs[0].0;
        assert_eq!(stamp.who().initiator(), Initiator::Person);
        assert_ne!(stamp.command().trail.frames().len(), 0);
    });
}

/// Row 8: a door given no limits takes no bytes (`unsupported`, nothing read); a sheet that declares more than the floor of the door
/// is refused when its limits are made.
#[test]
fn no_limits_means_no_bytes_and_the_floor_holds() {
    run(async {
        let g = Held::new(Notes::new(Rules::default()), ports(&[]));
        let (served, asked) = Served::of(b"x");
        let out = send(&plain(&g, "alice"), CREATE, served).await;
        assert!(out.failed && out.status == 501, "{out:?}");
        assert!(untouched(&asked));
    });
    let day = Duration::from_secs(1);
    assert!(BlobLimits::new(DOOR_BLOB_MAX_BYTES + 1, day).is_err());
    assert!(BlobLimits::new(0, day).is_err());
    assert!(BlobLimits::new(1, Duration::ZERO).is_err());
    assert!(BlobLimits::new(DOOR_BLOB_MAX_BYTES, fs_rpc::DOOR_BLOB_MAX_TIME).is_ok());
    assert!(BlobLimits::new(1, fs_rpc::DOOR_BLOB_MAX_TIME + day).is_err());
}

#[allow(dead_code)]
fn _kept(_: Sent) {}
