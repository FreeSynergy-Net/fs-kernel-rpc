//! Vault door V0-b: no seat that is not a human run holds a vault door. Every way a seat is made through the root's ports
//! (an AI seat, an MCP seat, a run seat) gets nothing from the door a `Start` holds, for all thirteen methods.
//!
//! Pattern: Test (in-process, a Null Object checked against the stamps of real seats). Why no real door: a seat is made from
//! [`Ports`], which has no vault door at all; the only door a module holds is [`Start::vault_door`], and the linked root gives
//! it [`NoVaultAccess`]. The host decorator's own refusals of bot and run stamps are rows K4 and K5 of the contract's kit.

use std::rc::Rc;

use fs_kernel_interfaces::module::{Actor, Invocation};
use fs_kernel_interfaces::object::{Frame, ProfileRef, Stamped};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_interfaces::vault::{
    AccessName, EntryKind, EntryLabel, NewEntry, NoVaultAccess, Purpose, VaultAccess, VaultReason,
};
use fs_kernel_types::{CheckedName as _, ObjectId, ProviderName, SecretId, Utc};

use super::guarded_support::client::{ALICE, run};
use super::{Attested, Ports, Seat};
use crate::linked::Start;
use crate::typed_support::facts;
use fs_kernel_way::Caller;

fn caller() -> Caller {
    Caller::made_up("1000", None)
}

fn stamp(seat: &Seat) -> Stamped {
    let asked = facts("vault.use", "Entry", "Update");
    seat.stamp(&asked, Invocation::default(), Utc::from_millis(0))
}

/// The seat of an AI front: a connection the system does not say is a person.
fn ai_seat() -> Seat {
    let ports = Ports::new(|_: &Caller| Actor::Bot, super::FixedPerson(person(ALICE)));
    ports.seat(&caller(), None).expect("an AI seat")
}

/// The seat of an MCP front: a module seat the host attests (a bot standing for nobody).
fn mcp_seat() -> Seat {
    let ports = Ports::new(
        |_: &Caller| Actor::Person,
        super::FixedPerson(person(ALICE)),
    );
    let mcp = Attested::Module(ProviderName::parse("mcp").expect("a name"));
    ports
        .seat_attested(&caller(), None, Some(mcp))
        .expect("an MCP seat")
}

/// The seat of a run, started by a person.
async fn run_seat() -> Seat {
    let ports = Ports::new(
        |_: &Caller| Actor::Person,
        super::FixedPerson(person(ALICE)),
    );
    let by = ports.seat(&caller(), None).expect("a person seat");
    let profile = ProfileRef::named("any").expect("a name");
    let run = ports
        .start_run(&by, profile, Frame::new("w", "i"), Utc::from_millis(0))
        .await
        .expect("a run");
    ports.seat(&caller(), Some(run)).expect("a run seat")
}

fn id() -> SecretId {
    SecretId::new(ObjectId([1; 16]))
}

fn new_entry() -> NewEntry {
    NewEntry::new(
        EntryKind::parse("stream-key").expect("a kind"),
        EntryLabel::parse("a key").expect("a label"),
    )
}

/// All thirteen methods answer `no-access`, none answers anything else.
async fn gives_nothing(door: &Rc<dyn VaultAccess>, stamped: &Stamped) -> bool {
    let name = AccessName::parse("runner:fs-module-broadcast").expect("a name");
    let purpose = Purpose::parse("deploy.broadcast-start").expect("a purpose");
    let answers = [
        door.lease(&id(), &purpose, stamped).await.map(|_| ()),
        door.show_once(&id(), stamped).await.map(|_| ()),
        door.input(&new_entry(), stamped).await.map(|_| ()),
        door.generate(&new_entry(), 8, stamped).await.map(|_| ()),
        door.rotate(&id(), stamped).await.map(|_| ()),
        door.confirm(&id(), stamped).await,
        door.cancel_rotate(&id(), stamped).await,
        door.disable(&id(), stamped).await,
        door.enable(&id(), stamped).await,
        door.forget(&id(), stamped).await,
        door.meta(&id(), stamped).await.map(|_| ()),
        door.list(stamped).await.map(|_| ()),
        door.allow(&id(), &name, stamped).await,
    ];
    answers
        .iter()
        .all(|a| matches!(a, Err(no) if no.reason() == VaultReason::NoAccess))
}

fn start_door() -> Rc<dyn VaultAccess> {
    Start::new(
        fs_kernel_trusted_path::PrivateDataDir::prepare(
            tempfile::tempdir().unwrap().path(),
            &crate::host_folder_check(),
        )
        .unwrap(),
        |_: &Caller| Actor::Bot,
    )
    .vault_door()
}

#[test]
fn every_seat_kind_gets_nothing_from_a_start_nobody_gave_a_door() {
    run(async {
        let door = start_door();
        let seats = [ai_seat(), mcp_seat(), run_seat().await];
        for seat in &seats {
            assert!(gives_nothing(&door, &stamp(seat)).await);
        }
        // The shapes: an AI seat and an MCP seat are bots; a run is a bot too, and it belongs to a run.
        assert_eq!(seats[0].context().actor(), Actor::Bot);
        assert_eq!(seats[1].context().actor(), Actor::Bot);
        assert!(seats[2].context().run().is_some() || seats[2].run().is_some());
    });
}

#[test]
fn a_door_the_root_set_to_the_null_object_gives_nothing_to_any_seat() {
    run(async {
        let start = Start::new(
            fs_kernel_trusted_path::PrivateDataDir::prepare(
                tempfile::tempdir().unwrap().path(),
                &crate::host_folder_check(),
            )
            .unwrap(),
            |_: &Caller| Actor::Bot,
        )
        .with_vault_door(Rc::new(NoVaultAccess));
        for seat in [ai_seat(), mcp_seat(), run_seat().await] {
            assert!(gives_nothing(&start.vault_door(), &stamp(&seat)).await);
        }
    });
}

/// The REAL AI seat (made by `narrow_to_ai` with the switch ON, STOP KI free and a profile wired) is a bot in no run, and the door
/// of a start gives it nothing: the floor "the vault is never reachable through MCP, whatever the switch says" (the removed key
/// comment). The host decorator refuses bot stamps itself (contract kit K4/K5); what THIS crate must keep is that the seat is
/// stamped as a bot, never as a person, so that refusal applies. Hand mutants: `narrow_to_ai` keeps the person's actor (red here
/// at the actor assert); the door of a start answers for a bot (red at `gives_nothing`).
#[test]
fn the_real_ai_seat_with_the_switch_on_is_a_bot_and_the_start_door_gives_it_nothing() {
    use super::{AiName, AiReaderProfile, NoPermits, Shipped};
    run(async {
        let ports = Ports::new(
            |_: &Caller| Actor::Person,
            super::FixedPerson(person(ALICE)),
        )
        .with_permits(Shipped(
            NoPermits,
            AiReaderProfile::from_lines("note.list\n").expect("a list"),
        ))
        .with_ai_switch(|| true)
        .with_stop_ki(|| false);
        let by = ports.seat(&caller(), None).expect("a person seat");
        assert_eq!(
            by.context().actor(),
            Actor::Person,
            "the control is a person"
        );
        let ai = ports
            .narrow_to_ai(
                &caller(),
                &by,
                AiName::parse("claude-strategy").expect("a name"),
            )
            .await
            .expect("an AI seat: the switch is ON");
        assert_eq!(ai.context().actor(), Actor::Bot, "an AI seat is a bot");
        assert!(ai.run().is_none(), "and in no run");
        assert!(gives_nothing(&start_door(), &stamp(&ai)).await);
    });
}
