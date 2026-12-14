//! The conformance kit `run_proofs` against the real table, door and links. Inside the crate for the clock of the table.
//!
//! Pattern: Abstract Factory (the fixture of the kit) over a Test Spy module whose page reader and rules log their name.
//! Counter-proofs (mutants, run by hand): `meant = found.is_some()` in `table.rs`; `seen = true` in `door.rs`.

#![allow(clippy::result_large_err)]

mod floor;
mod gate;
mod module;

use crate::typed_support::{facts, key, keys, kind, sight};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use fs_kernel_interfaces::module::{Actor, Declaration, Refusal};
use fs_kernel_interfaces::object::{
    Budget, Command, DEPTH, Dispatch, Frame, Keyed as _, Link, NO_SOCKET, ObjectRef, PROOF_ROWS,
    Pending, Permit, Permits, ProfileRef, ProofFixture, ProofScene, ProofSeat, ProofSkip,
    ProofWorld, Reply, Router, SECONDS, STEPS, Sight, SocketSide, WrittenDown, run_proofs,
};
use fs_kernel_interfaces::owner::fake::person;
use fs_types::{PersonRef, Utc};

use self::module::{Log, Rules, Tasks};
use super::super::{Guarded, Ports, Run, Seat};
use super::receive::shown;
use super::{Linked, Redeemer};
use crate::handled::ReadForms;
use crate::linked::Redeemable;
use crate::transport::Caller;

const ALICE: &str = "urn:uuid:00000000-0000-0000-0000-00000000000a";
const BOB: &str = "urn:uuid:00000000-0000-0000-0000-00000000000b";
const AUDIENCE: &str = "net.test.Comment";
const BYSTANDER: &str = "net.test.Other";
const SET: &str = "task.set";

struct Lists;

impl Permits for Lists {
    fn permit<'a>(&'a self, _: &'a ProfileRef) -> Reply<'a, Permit> {
        let permit = Permit::of(
            keys(["form.read", SET]),
            Vec::new(),
            Budget::of([(STEPS, 100), (SECONDS, 3600), (DEPTH, 4)]),
        );
        Box::pin(std::future::ready(Ok(permit.expect("a permit"))))
    }
}

struct World {
    scene: ProofScene,
    owner: Guarded<Tasks>,
    steps: Log,
    got: Rc<RefCell<Vec<Command>>>,
    asker: Linked<Tasks>,
    other: Linked<Tasks>,
    run_asker: Linked<Tasks>,
    audience: Redeemer,
    bystander: Redeemer,
    nameless: Redeemer,
    run_audience: Redeemer,
}

fn who(name: &str) -> PersonRef {
    person(name)
}

#[allow(clippy::unnecessary_wraps)] // the links take the `Option` of `Ports::seat`
fn seat(owner: &Guarded<Tasks>, caller: &str, run: Option<Rc<Run>>) -> Option<Rc<Seat>> {
    let seat = owner.ports().seat(&Caller::new(caller, None), run);
    Some(Rc::new(seat.expect("a seat")))
}

async fn world() -> World {
    let (steps, got) = (Log::default(), Rc::default());
    let tasks = Tasks {
        rules: Rules(steps.clone()),
        declared: Declaration::of(vec![facts(SET, "Task", "Update")]).expect("declared"),
        steps: steps.clone(),
        got: Rc::clone(&got),
    };
    let ports = Ports::new(
        |c: &Caller| match c.id() {
            "bot" => Actor::Bot,
            _ => Actor::Person,
        },
        |c: &Caller| Some(who(if c.id() == "b" { BOB } else { ALICE })),
    )
    .with_permits(Lists);
    let owner = Guarded::new(tasks, ports).provable("Task", &ReadForms::new("rows@1", "one@1"));
    let by = seat(&owner, "a", None).expect("seat");
    let profile = ProfileRef::named("any").expect("a name");
    let run = owner
        .ports()
        .start_run(&by, profile, Frame::new("w", "i"), Utc::from_millis(0))
        .await
        .expect("a run");
    let scene = ProofScene {
        kind: kind("Task"),
        seen: "t1".into(),
        other_seen: "t2".into(),
        unseen: "secret".into(),
        unknown: "gone".into(),
        other_kind: kind("Note"),
        audience: AUDIENCE.into(),
        bystander: BYSTANDER.into(),
        person: who(ALICE),
        other_person: who(BOB),
        cap: super::table::CAP,
    };
    World {
        asker: owner.linked(seat(&owner, "a", None)),
        other: owner.linked(seat(&owner, "b", None)),
        run_asker: owner.linked(seat(&owner, "a", Some(run.clone()))),
        audience: owner.redeemer(AUDIENCE, seat(&owner, "a", None)),
        bystander: owner.redeemer(BYSTANDER, seat(&owner, "a", None)),
        nameless: owner.redeemer("", seat(&owner, "a", None)),
        run_audience: owner.redeemer(AUDIENCE, seat(&owner, "a", Some(run))),
        scene,
        owner,
        steps,
        got,
    }
}

impl ProofWorld for World {
    fn scene(&self) -> &ProofScene {
        &self.scene
    }

    fn seat(&self, seat: ProofSeat) -> &dyn Dispatch {
        match seat {
            ProofSeat::Asker => &self.asker,
            ProofSeat::OtherAsker => &self.other,
            ProofSeat::RunAsker => &self.run_asker,
            ProofSeat::Audience => &self.audience,
            ProofSeat::Bystander => &self.bystander,
            ProofSeat::Nameless => &self.nameless,
            ProofSeat::RunAudience => &self.run_audience,
        }
    }

    fn pass_time(&self, by: Duration) -> Pending<'_, ()> {
        Box::pin(async move { self.owner.proofs.table.borrow_mut().skew += by })
    }

    fn take_door_steps(&self) -> Vec<String> {
        std::mem::take(&mut *self.steps.lock().expect("log"))
    }

    fn route(&self, stranger: Box<dyn Link>) -> Result<Box<dyn Dispatch + '_>, Refusal> {
        let mut router = Router::new();
        let own = self.owner.redeemer(AUDIENCE, seat(&self.owner, "a", None));
        router.add(Box::new(own))?;
        router.add(stranger)?;
        Ok(Box::new(router))
    }

    fn receive<'a>(
        &'a self,
        command: &'a Command,
        param: &'a str,
        expected: Sight,
        actor: Actor,
        person: PersonRef,
    ) -> Reply<'a, Sight> {
        shown(&self.audience, command, param, expected, actor, person)
    }

    fn recorded_command(&self) -> Command {
        let mut command = Command::new(kind("Task"), "Update", &key(SET));
        command.what.record = Some("t1".into());
        command
    }

    fn write_down(&self, command: Command) -> Pending<'_, WrittenDown> {
        Box::pin(async move {
            self.asker.send(command).await.expect("accepted");
            let mut kept = WrittenDown::default();
            kept.replayable.clone_from(&self.got.borrow());
            kept.texts = kept.replayable.iter().map(|c| format!("{c:?}")).collect();
            kept.texts.extend(self.take_door_steps());
            kept
        })
    }
}

struct Real;

impl ProofFixture for Real {
    fn linked(&self) -> Pending<'_, Box<dyn ProofWorld>> {
        Box::pin(async { Box::new(world().await) as Box<dyn ProofWorld> })
    }

    fn socket(&self) -> SocketSide<'_> {
        SocketSide::NoneUntilOe2
    }
}

fn local<F: Future>(f: F) -> F::Output {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    tokio::task::LocalSet::new().block_on(&rt, f)
}

#[test]
fn the_real_table_passes_the_kit_linked_and_skips_only_the_socket_row() {
    local(async {
        let report = run_proofs(&Real).await;
        assert!(report.failures.is_empty(), "{report}");
        assert_eq!(
            report.skipped,
            [ProofSkip {
                row: PROOF_ROWS[15],
                why: NO_SOCKET
            }]
        );
    });
}

/// What the kit cannot see: rule 7, the floor of the owner, and what the two links do not do.
#[test]
fn the_text_is_256_bit_and_each_link_does_only_its_own() {
    local(async {
        let w = world().await;
        let sight = sight("Task", "t1", "get");
        let ask = fs_kernel_interfaces::object::ProofAsk::new(sight.clone(), AUDIENCE);
        let a = w.asker.prove(ask.clone()).await.expect("a proof");
        let b = w.asker.prove(ask.clone()).await.expect("a proof");
        assert_eq!(a.expose().len(), 64);
        assert!(a.expose().bytes().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a.expose(), b.expose());
        // A redeemer asks for nothing, the program's own link redeems nothing.
        let no = w.audience.prove(ask.clone()).await.expect_err("no");
        assert_eq!(no.kind().key(), "unsupported");
        assert_eq!(
            w.audience
                .send(w.recorded_command())
                .await
                .expect_err("no")
                .status()
                .code(),
            403
        );
        let redeem = fs_kernel_interfaces::object::Redeem::new(
            a.clone(),
            sight.clone(),
            Actor::Person,
            who(ALICE),
        );
        assert_eq!(
            w.asker.redeem(redeem.clone()).await,
            Err(fs_kernel_interfaces::object::not_shown())
        );
        // A kind that was not made provable is proven to nobody; so is a word outside the floor.
        let note = crate::typed_support::sight("Note", "t1", "get");
        let other = fs_kernel_interfaces::object::ProofAsk::new(note, AUDIENCE);
        assert_eq!(
            w.asker.prove(other).await.expect_err("no").kind().key(),
            "unsupported"
        );
        let no = Sight::new(&ObjectRef::new(kind("Task"), "t1"), "delete")
            .expect_err("no sight to ask with");
        assert_eq!(no.kind().key(), "unprovable-word");
    });
}

/// A proof dies with the connection that asked for it.
#[test]
fn a_proof_does_not_outlive_its_connection() {
    local(async {
        let w = world().await;
        let sight = sight("Task", "t1", "get");
        let short = w.owner.linked(seat(&w.owner, "a", None));
        let proof = short
            .prove(fs_kernel_interfaces::object::ProofAsk::new(
                sight.clone(),
                AUDIENCE,
            ))
            .await
            .expect("a proof");
        drop(short);
        let redeem =
            fs_kernel_interfaces::object::Redeem::new(proof, sight, Actor::Person, who(ALICE));
        assert_eq!(
            w.audience.redeem(redeem).await,
            Err(fs_kernel_interfaces::object::not_shown())
        );
    });
}

/// Card C-L1: the seat of a link between modules is a bot, even at a door whose own links are persons.
#[tokio::test(flavor = "current_thread")]
async fn the_redeemer_of_another_module_sits_as_a_bot() {
    let world = world().await;
    let at_door = seat(&world.owner, "a", None).expect("seat");
    assert_eq!(at_door.context().actor(), Actor::Person);
    let link = Redeemable::redeemer_for(&world.owner, AUDIENCE, &Caller::new("a", None));
    assert_eq!(link.actor(), Some(Actor::Bot));
}
