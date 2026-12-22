//! The initiator the door stamps (rows RA1-RA5): a command declared `not_for_ai` is refused to an AI seat, to a module seat and to
//! a seat nobody can place, and is answered for a person in person and for a run a person started, through the real door
//! (`Ports::clears_declared`). The chains the door cannot start (a first run of an AI seat) are in `guarded/initiator_tests.rs`.
//!
//! Pattern: Test (in-process, no socket; a fake `Permits` stands for the store of profiles).
#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

mod guarded_profile_support;
mod guarded_support;
mod reach_support;
mod typed_support;

use fs_kernel_interfaces::module::{Declaration, Initiator};
use fs_kernel_interfaces::object::{Budget, DEPTH, Frame, Permit, SECONDS, STEPS};
use fs_kernel_types::{CheckedName as _, ProviderName, Utc};
use fs_kernel_way::Caller;
use fs_rpc::{AiName, AiReaderProfile, Attested, Ports, START_COMMAND, Seat, Shipped};
use guarded_profile_support::{FakePermits, ports, profile};
use typed_support::{facts, keys};

const OPEN: &str = "note.open";
const SET: &str = "note.set";

fn at() -> Utc {
    Utc::from_millis(0)
}

fn declaration() -> Declaration {
    Declaration::of(vec![
        facts(OPEN, "Note", "Read").reading("get"),
        facts(SET, "Note", "Update").not_for_ai(),
    ])
    .expect("a declaration")
}

/// Ports whose profiles list both commands and `run.start`; the AI reader lists both commands too, the switch is on.
fn host() -> Ports {
    let budget = Budget::of([(STEPS, 100), (DEPTH, 5), (SECONDS, 3600)]);
    let all = Permit::of(keys([OPEN, SET, START_COMMAND]), Vec::new(), budget).expect("a permit");
    let store = FakePermits::of(&[("work", all.clone()), ("child", all)]);
    let list = AiReaderProfile::from_lines("note.open\nnote.set\n").expect("a list");
    ports(&[])
        .with_permits(Shipped(store, list))
        .with_ai_switch(|| true)
        .with_stop_ki(|| false)
}

fn caller(id: &str) -> Caller {
    Caller::made_up(id, None)
}

async fn detail(ports: &Ports, seat: &Seat, key: &str) -> Option<String> {
    let asked = ports.clears_declared(seat, &declaration(), key, at()).await;
    asked.err().map(|no| no.detail().to_owned())
}

async fn first_run(ports: &Ports, frame: Frame) -> Seat {
    let by = ports.seat(&caller("alice"), None).expect("a person");
    let run = ports
        .start_run(&by, profile("work"), frame, at())
        .await
        .expect("a run");
    ports
        .seat(&caller("runalice"), Some(run))
        .expect("a run seat")
}

#[tokio::test(flavor = "current_thread")]
async fn ra1_a_person_in_person_is_stamped_person_and_passes() {
    let ports = host();
    let seat = ports.seat(&caller("alice"), None).expect("a seat");
    assert_eq!(seat.context().initiator(), Initiator::Person);
    assert_eq!(detail(&ports, &seat, SET).await, None);
}

#[tokio::test(flavor = "current_thread")]
async fn ra2_an_ai_seat_is_stamped_ai_and_refused_on_a_command_not_for_ai() {
    let ports = host();
    let from = ports.seat(&caller("alice"), None).expect("a seat");
    let name = AiName::parse("claude-strategy").expect("a name");
    let ai = ports
        .narrow_to_ai(&caller("alice"), &from, name)
        .await
        .expect("an AI seat");
    assert_eq!(ai.context().initiator(), Initiator::Ai);
    assert_eq!(
        detail(&ports, &ai, SET).await.as_deref(),
        Some("ai-not-allowed")
    );
    // Only the command declared so is refused: a plain one is answered by the profile of the AI reader.
    assert_eq!(detail(&ports, &ai, OPEN).await, None);
}

#[tokio::test(flavor = "current_thread")]
async fn ra3_a_run_a_person_started_passes() {
    let ports = host();
    let seat = first_run(&ports, Frame::new("test", "one")).await;
    assert_eq!(seat.context().initiator(), Initiator::Person);
    assert_eq!(detail(&ports, &seat, SET).await, None);
}

#[tokio::test(flavor = "current_thread")]
async fn ra4_a_child_and_a_grandchild_of_a_person_keep_the_person() {
    let ports = host();
    let mut seat = first_run(&ports, Frame::new("test", "one")).await;
    for step in ["a", "b"] {
        let run = ports
            .start_run(&seat, profile("child"), Frame::new("test", step), at())
            .await
            .expect("a child");
        seat = ports.seat(&caller("runalice"), Some(run)).expect("a seat");
        assert_eq!(seat.context().initiator(), Initiator::Person);
    }
    assert_eq!(detail(&ports, &seat, SET).await, None);
}

#[tokio::test(flavor = "current_thread")]
async fn ra5_nothing_a_caller_says_sets_the_initiator() {
    let ports = host();
    // The frame and the profile name are the caller's words: naming an initiator in them changes nothing.
    for (who, what) in [
        ("test", "ai"),
        ("ai", "initiator=ai"),
        ("initiator", "Person"),
    ] {
        let seat = first_run(&ports, Frame::new(who, what)).await;
        assert_eq!(seat.context().initiator(), Initiator::Person, "{who}");
    }
    // A bot nobody attested is nobody the door can place: refused, never read as a person.
    let bot = ports.seat(&caller("runalice"), None).expect("a seat");
    assert_eq!(bot.context().initiator(), Initiator::Unknown);
    assert_eq!(
        detail(&ports, &bot, SET).await.as_deref(),
        Some("ai-not-allowed")
    );
    // A module's seat is a module, and not a person either.
    let module = Attested::Module(ProviderName::parse("group").expect("a name"));
    let seat = ports
        .seat_attested(&caller("alice"), None, Some(module))
        .expect("a seat");
    assert_eq!(seat.context().initiator(), Initiator::Module);
    assert_eq!(
        detail(&ports, &seat, SET).await.as_deref(),
        Some("ai-not-allowed")
    );
}
