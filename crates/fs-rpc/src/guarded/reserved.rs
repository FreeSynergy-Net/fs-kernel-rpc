//! The profile names the door reserves for itself.
//!
//! Pattern: Specification (is this name reserved) - only the door stamps a reserved name; nobody starts a run under one.
//! Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_kernel_interfaces::module::Refusal;
use fs_kernel_interfaces::object::{ProfileRef, SEAT_PROFILE_PREFIX};

use super::neighbour::NEIGHBOUR_READ;

/// Pattern: Specification - the reserved profile names: [`NEIGHBOUR_READ`] and everything under `seat.`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Reserved;

impl Reserved {
    /// Whether `profile` is a name only the door may stamp.
    #[must_use]
    pub(super) fn names(profile: &ProfileRef) -> bool {
        profile.name() == NEIGHBOUR_READ || profile.name().starts_with(SEAT_PROFILE_PREFIX)
    }

    /// `forbidden` `reserved-profile` for a run that asks a reserved profile.
    ///
    /// # Errors
    /// `asked` is reserved.
    pub(crate) fn refuse_run(asked: &ProfileRef) -> Result<(), Refusal> {
        if Self::names(asked) {
            return Err(Refusal::forbidden("reserved-profile"));
        }
        Ok(())
    }
}
