//! Two rows the kit does not have (review of OE-3, T1 and T2): the profile step of `prove`, and "nobody" as an audience.
//!
//! Pattern: Test over the same world as the kit.
//! Counter-proofs (mutants, run by hand): no profile step in `door.rs` (`read_door`); no `audience.is_empty()` in `door.rs`;
//! no `held_by.is_empty()` in `Proofs::redeem`.

use fs_kernel_interfaces::module::Actor;
use fs_kernel_interfaces::object::{Dispatch, ProofAsk, Redeem, Sight, not_shown};

use super::super::super::seat::MADE;
use super::super::table::Asker;
use super::{AUDIENCE, local, seat, who, world};

fn sight() -> Sight {
    crate::typed_support::sight("Task", "t1", "get")
}

/// T1: the rules would let a bot read `t1`, the profile step does not; a person's `prove` goes through that step.
#[test]
fn a_bot_without_a_run_gets_no_proof_and_a_person_passes_the_profile_step() {
    local(async {
        let w = world().await;
        let bot = w.owner.linked(seat(&w.owner, "bot", None));
        let ask = ProofAsk::new(sight(), AUDIENCE);
        assert_eq!(bot.prove(ask.clone()).await.err(), Some(not_shown()));
        MADE.with_borrow_mut(Vec::clear);
        w.asker.prove(ask).await.expect("a proof");
        let asked: Vec<String> = MADE.with_borrow(|made| {
            let keys = made.iter().map(|s| s.command().what.command.clone());
            keys.collect()
        });
        assert_eq!(asked, ["form.read"], "the profile step");
    });
}

/// T2: no proof "for nobody", and a link stamped with the empty key redeems nothing even if such a row existed.
#[test]
fn nobody_is_no_audience_and_no_identity() {
    local(async {
        let w = world().await;
        let ask = ProofAsk::new(sight(), "");
        assert_eq!(w.asker.prove(ask).await.err(), Some(not_shown()));
        let by = seat(&w.owner, "a", None).expect("seat");
        let cx = by.context();
        let asker = Asker {
            actor: cx.actor(),
            person: cx.person().clone(),
            connection: cx.link().clone(),
        };
        let table = &w.owner.proofs.table;
        let proof = table.borrow_mut().issue(sight(), String::new(), asker);
        let proof = proof.expect("a row nobody can get through the door");
        let redeem = Redeem::new(proof, sight(), Actor::Person, who(super::ALICE));
        assert_eq!(w.nameless.redeem(redeem).await, Err(not_shown()));
    });
}
