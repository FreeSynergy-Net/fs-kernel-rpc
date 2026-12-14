//! The shipped profile of a link between modules that reads.
//!
//! Pattern: Decorator over the port `Permits` - the one shipped profile is answered from its data file and is never
//! shadowed; every other name is the store behind. Deviation: none; a stage is data, the door only reads what is listed.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_interfaces::module::{Actor, Context, Refusal};
use fs_interfaces::object::{Budget, Permit, Permits, ProfileRef, Reply};
use fs_types::{CheckedName as _, CommandKey};

/// The name of the profile of every read link between modules. Stamped by the door; no caller names it.
pub const NEIGHBOUR_READ: &str = "neighbour-read";

const SHIPPED: &str = include_str!("../../data/neighbour-read.profile");

/// Pattern: Decorator - a module that publishes puts this into its ports ([`Ports::with_permits`](crate::Ports::with_permits));
/// without it a read link is refused (`unknown-profile`).
pub struct NeighbourRead<P: Permits>(pub P);

impl<P: Permits> Permits for NeighbourRead<P> {
    fn permit<'a>(&'a self, profile: &'a ProfileRef) -> Reply<'a, Permit> {
        if profile.name() != NEIGHBOUR_READ {
            return self.0.permit(profile);
        }
        let commands = SHIPPED
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .filter_map(|l| CommandKey::parse(l).ok());
        let permit = Permit::of(commands, Vec::new(), Budget::default());
        Box::pin(std::future::ready(permit))
    }
}

/// Pattern: Value Object (the mark of a neighbour seat) - the answer to "is this context a read link between modules?".
///
/// Sound because of ONE rule: the profile name [`NEIGHBOUR_READ`] is reserved. Only the door stamps it (`Ports::neighbour_seat`);
/// a run can never carry it, because `start_run` refuses it ([`NeighbourMark::refuse_run`]). So a bot context in a run of
/// that name IS a neighbour, and nothing a caller or the owner starts can look like one.
#[derive(Clone, Copy, Debug)]
pub struct NeighbourMark;

impl NeighbourMark {
    /// Whether `cx` is the context of a read link between modules.
    #[must_use]
    pub fn of(cx: &Context) -> bool {
        cx.actor() == Actor::Bot && cx.run().is_some_and(|run| run.name() == NEIGHBOUR_READ)
    }

    /// `forbidden` `reserved-profile` for a run that asks the reserved profile: nobody starts a run under it.
    ///
    /// # Errors
    /// `asked` is the reserved profile.
    pub(crate) fn refuse_run(asked: &ProfileRef) -> Result<(), Refusal> {
        if asked.name() == NEIGHBOUR_READ {
            return Err(Refusal::forbidden("reserved-profile"));
        }
        Ok(())
    }
}
