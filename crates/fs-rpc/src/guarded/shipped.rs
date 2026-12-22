//! Shipped permit profiles: standing profiles a module ships as data, answered by the door and never shadowed.
//!
//! Pattern: Decorator over the port `Permits` + Strategy ([`ShippedProfiles`], one source per sort of shipped profile).
//! Deviation: none; generalised from `NeighbourRead`, which is now one source ([`NeighbourData`]) of it.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_kernel_interfaces::object::{Budget, Permit, Permits, ProfileRef, Reply};
use fs_kernel_types::CommandKey;

/// Pattern: Strategy - a source of shipped profiles: for a profile name it owns, the command keys the profile lists.
pub trait ShippedProfiles {
    /// The commands of `profile`; `None`: not a profile of this source (the store behind answers). A name of this source
    /// that lists nothing answers `Some` of an empty list: a shipped name is NEVER given to the store behind.
    fn commands(&self, profile: &ProfileRef) -> Option<Vec<CommandKey>>;
}

/// The answer of `source` for `profile`, else the store `behind`.
pub(super) fn answer<'a>(
    source: &dyn ShippedProfiles,
    behind: &'a dyn Permits,
    profile: &'a ProfileRef,
) -> Reply<'a, Permit> {
    let Some(commands) = source.commands(profile) else {
        return behind.permit(profile);
    };
    let permit = Permit::of(commands, Vec::new(), Budget::default());
    Box::pin(std::future::ready(permit))
}

/// Pattern: Decorator - the shipped profiles of `S` in front of the store `P`. Shipped = read-only: nobody widens them.
pub struct Shipped<P: Permits, S: ShippedProfiles>(pub P, pub S);

impl<P: Permits, S: ShippedProfiles> Permits for Shipped<P, S> {
    fn permit<'a>(&'a self, profile: &'a ProfileRef) -> Reply<'a, Permit> {
        answer(&self.1, &self.0, profile)
    }
}
