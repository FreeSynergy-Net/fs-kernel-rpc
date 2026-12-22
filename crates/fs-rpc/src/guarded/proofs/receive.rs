//! The receiving side of a proof: the door of a module that got a command asks the owner.
//!
//! Pattern: Facade - pick the proof of ONE parameter and redeem it, in the one order rule 9 allows.

use fs_kernel_interfaces::module::Actor;
use fs_kernel_interfaces::object::{Command, Dispatch, Redeem, Reply, Sight};
use fs_kernel_types::PersonRef;

/// May the caller stamped `actor` / `person` see `expected`? Takes the proof `command` names for `param` (a parameter
/// that declares `sees`) and redeems it over `owner` - the routing the door was handed at its start, which finds the
/// owner by the KIND it expects. `actor` and `person` come from the door's own stamp, never from the command.
///
/// The refusals are those of [`Command::proof_for`] (before any redeem) and `not-shown`.
pub(super) fn shown<'a>(
    owner: &'a dyn Dispatch,
    command: &Command,
    param: &str,
    expected: Sight,
    actor: Actor,
    person: PersonRef,
) -> Reply<'a, Sight> {
    match command.proof_for(param) {
        Ok(proof) => owner.redeem(Redeem::new(proof.clone(), expected, actor, person)),
        Err(refusal) => Box::pin(std::future::ready(Err(refusal))),
    }
}
