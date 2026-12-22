//! Door rows RA3 and RA4 for the chains the door cannot start today (a first run of an AI seat is refused): a child run copies
//! the initiator of its parent, so a grandchild of an AI is still the AI's, and a person's chain stays a person's.
//!
//! Pattern: Test double (Fake) - a store that gives every profile the same permit; the first run of the chain is made by the
//! test seam `Run::first_for_test`, every child by the real `Ports::start_run`.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use std::rc::Rc;

use fs_kernel_interfaces::module::{Actor, Declaration, Initiator};
use fs_kernel_interfaces::object::{
    Budget, DEPTH, Frame, Permit, Permits, ProfileRef, Reply, SECONDS, STEPS,
};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_types::{CheckedName as _, Utc};

use super::ai::AiName;
use super::attested::Attested;
use super::guarded_support::client::ALICE;
use super::initiator::initiator_of;
use super::{FixedPerson, Ports, Run, START_COMMAND};
use crate::ProviderName;
use crate::typed_support::{facts, keys};
use fs_kernel_way::Caller;

const SET: &str = "note.set";

/// Every profile is this permit: it lists the commands of the rows and `run.start`.
struct Everything;

impl Permits for Everything {
    fn permit<'a>(&'a self, _: &'a ProfileRef) -> Reply<'a, Permit> {
        let permit = Permit::of(
            keys([SET, START_COMMAND]),
            Vec::new(),
            Budget::of([(STEPS, 100), (DEPTH, 5), (SECONDS, 3600)]),
        );
        Box::pin(std::future::ready(permit))
    }
}

fn ports() -> Ports {
    Ports::new(|_: &Caller| Actor::Bot, FixedPerson(person(ALICE))).with_permits(Everything)
}

fn declaration() -> Declaration {
    Declaration::of(vec![facts(SET, "Note", "Update").not_for_ai()]).expect("a declaration")
}

fn named(name: &str) -> ProfileRef {
    ProfileRef::named(name).expect("a name")
}

/// A grandchild of a first run started by `who`, every step by the real door.
async fn grandchild(ports: &Ports, who: Initiator) -> Rc<Run> {
    let root = Run::first_for_test((person(ALICE), who), named("root"));
    let caller = Caller::made_up("run", None);
    let mut run = root;
    for step in ["child", "grandchild"] {
        let by = ports.seat(&caller, Some(run)).expect("a run seat");
        run = ports
            .start_run(
                &by,
                named(step),
                Frame::new("test", step),
                Utc::from_millis(0),
            )
            .await
            .expect("a child");
    }
    run
}

async fn refused_as(ports: &Ports, run: &Rc<Run>) -> Option<String> {
    let seat = ports
        .seat(&Caller::made_up("run", None), Some(run.clone()))
        .expect("a seat");
    let asked = ports
        .clears_declared(&seat, &declaration(), SET, Utc::from_millis(0))
        .await;
    asked.err().map(|no| no.detail().to_owned())
}

#[tokio::test(flavor = "current_thread")]
async fn ra4_a_grandchild_of_an_ai_is_the_ais_and_is_refused() {
    let ports = ports();
    let run = grandchild(&ports, Initiator::Ai).await;
    assert_eq!(run.initiator(), Initiator::Ai);
    assert_eq!(
        refused_as(&ports, &run).await.as_deref(),
        Some("ai-not-allowed")
    );
}

#[tokio::test(flavor = "current_thread")]
async fn ra4_a_grandchild_of_a_person_is_the_persons_and_passes() {
    let ports = ports();
    let run = grandchild(&ports, Initiator::Person).await;
    assert_eq!(run.initiator(), Initiator::Person);
    assert_eq!(refused_as(&ports, &run).await, None);
}

#[tokio::test(flavor = "current_thread")]
async fn ra3_a_run_nobody_stamped_fails_closed() {
    let ports = ports();
    let run = grandchild(&ports, Initiator::Unknown).await;
    assert_eq!(
        refused_as(&ports, &run).await.as_deref(),
        Some("ai-not-allowed")
    );
}

#[test]
fn an_ai_or_module_attestation_wins_over_the_run() {
    // Advisor card: the pair is unreachable today (context_for returns None for it), but the mapping itself must not soften it.
    let run = Run::first_for_test((person(ALICE), Initiator::Person), named("root"));
    let ai = Attested::Ai(AiName::parse("claude-strategy").expect("a name"));
    let module = Attested::Module(ProviderName::parse("group").expect("a name"));
    assert_eq!(
        initiator_of(Some(&run), Some(&ai), Actor::Bot),
        Initiator::Ai
    );
    assert_eq!(
        initiator_of(Some(&run), Some(&module), Actor::Bot),
        Initiator::Module
    );
    assert_eq!(
        initiator_of(Some(&run), None, Actor::Bot),
        Initiator::Person
    );
}
