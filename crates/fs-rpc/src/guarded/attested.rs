//! What the HOST of a connection says it knows about the peer: the program, or the module.
//!
//! Pattern: Value Object (a closed value of two kinds) applied at ONE place ([`Attested::context_for`]). Deviation: none.
//!
//! The door never takes the program or the module from the wire ([`Claimed::program`](fs_kernel_interfaces::module::Claimed) is a
//! call argument and is no proof). `Module` is made only by the door's own link stamping (`Ports::neighbour_seat`, the read link
//! the door holds); `Program` is what the starter hands for the program's window, through `Composition::with_window_attested`.
//! No attestation: no program, no module seat.

use fs_kernel_interfaces::module::{
    Actor, Caller as WhoCaller, Connection, Context, ModuleSeat, ProgramName,
};
use fs_kernel_types::{BasicValue as _, PersonArt, PersonRef, Reference};

use super::ai::AiName;
use super::run::Run;
use crate::ProviderName;

/// Pattern: Value Object - what the host attests about the other end of a connection. `#[non_exhaustive]`: a new kind of
/// proof is a new variant, matched in [`Attested::context_for`] only.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Attested {
    /// The connection belongs to this program (`Context::of_program`).
    Program(ProgramName),
    /// The connection is the seat of this module (`Context::as_module_seat`).
    Module(ProviderName),
    /// The connection NARROWED itself to this AI (`Ports::narrow_to_ai`): a bot standing for the PERSON of the connection, held to `seat.ai.reader`.
    Ai(AiName),
}

/// A person nobody is: a random reference of its own, so no rule that goes by person gives a module seat anybody's view.
pub(super) fn nobody() -> Option<PersonRef> {
    Some(PersonRef {
        id: Reference::parse(&format!("urn:uuid:{}", uuid::Uuid::new_v4())).ok()?,
        art: PersonArt::Person,
        abzug: None,
    })
}

impl Attested {
    /// THE place that applies an attestation to the context of a connection.
    ///
    /// - `None`: the context of the connection, nothing more (no program, no module seat).
    /// - `Program`: the same context, of that program.
    /// - `Ai`: a BOT standing for the PERSON of the connection (never more than that person's own seat sees) with no module seat and no run, never in person (the standing profile `seat.ai.reader` is put
    ///   on the seat by [`Ports`](super::Ports), from data). `ai_open` is false (the switch is off or STOP KI is pulled): no seat at
    ///   all (`None`, fail closed); a connection that belongs to a run: none either.
    /// - `Module`: a BOT standing for NOBODY with the seat of that module (held to `seat.<provider>` at step 2b), WITHOUT a run (a seat in a run is
    ///   refused as `seat-only`; the read link is this same `Module` seat, and `neighbour_seat` puts its profile in a run AFTER
    ///   `seat_asking`, so it never passes a seat-only command). A name that maps to
    ///   no profile, or a connection that belongs to a run: no seat at all (`None`, fail closed).
    pub(super) fn context_for(
        attested: Option<Self>,
        who: WhoCaller,
        (actor, person): (Actor, PersonRef),
        connection: &Connection,
        run: Option<&Run>,
        ai_open: bool,
    ) -> Option<Context> {
        let base = |actor, person| Context::from_connection(who, actor, person).over(connection);
        match attested {
            None => Some(base(actor, person)),
            Some(Self::Program(program)) => Some(base(actor, person).of_program(program)),
            Some(Self::Module(module)) => {
                if run.is_some() {
                    return None;
                }
                let seat = ModuleSeat::verified_by_door(module)?;
                Some(base(Actor::Bot, nobody()?).as_module_seat(seat))
            }
            Some(Self::Ai(_)) => {
                if run.is_some() || !ai_open {
                    return None;
                }
                // The person of the connection the narrowing came from: an AI never sees more than that person's own seat.
                Some(base(Actor::Bot, person))
            }
        }
    }
}
