//! Who started a seat: the ONE place the door maps what it attested to the initiator the context is stamped with.
//!
//! Pattern: Value Object mapping (a pure function of what the door itself holds, applied at ONE place). Deviation: none.
//!
//! Only the door's own facts go in: the run the seat belongs to (its initiator is copied from the run that started it, never
//! from `asked`, the frame, an argument or the wire), what the host attested, and the actor the system says. Nothing a caller
//! sends reaches this file.

use fs_kernel_interfaces::module::{Actor, Initiator};

use super::attested::Attested;
use super::run::Run;

/// THE mapping: an attestation of an AI or a module always wins (never softened by a run); otherwise a run's seat takes the
/// initiator of its run; otherwise a person's own
/// connection -> `Person`, anything else (a bot nobody attested, an unknown kind) -> `Unknown`, which fails closed.
pub(super) fn initiator_of(
    run: Option<&Run>,
    attested: Option<&Attested>,
    actor: Actor,
) -> Initiator {
    match attested {
        Some(Attested::Ai(_)) => return Initiator::Ai,
        Some(Attested::Module(_)) => return Initiator::Module,
        _ => {}
    }
    if let Some(run) = run {
        return run.initiator();
    }
    match attested {
        None | Some(Attested::Program(_)) if actor == Actor::Person => Initiator::Person,
        _ => Initiator::Unknown,
    }
}
