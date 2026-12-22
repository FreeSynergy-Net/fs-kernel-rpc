//! What the root heard of the owner, and the ONE rule for a module that needs the owner when there is none.
//!
//! Pattern: State (not asked -> told -> no owner) + Null Object (the stand-in door of a module that was not made).
//! Extends: `Made` for the stand-in.
//!
//! SECURITY: fail closed, rules in one place. With no owner nobody gets a right: no start value gets an owner, no seat or
//! program is derived from the absence, and a module that needs the owner ([`OwnerNeed::Needs`], the default) is NOT made
//! at all; its door is the empty door that refuses every call `owner-no-me` (`not-set-up-yet` 503; pages empty with the
//! notice). A module that does not need one is made as usual and still gets no owner in its start value.

use std::io;

use capnp::capability::Client;
use fs_kernel_interfaces::owner::OwnerProblem;
use fs_kernel_types::{CheckedName as _, PersonRef};

use super::super::{Made, Maker, OwnerNeed, Start};
use crate::transport::PerConnection;
use crate::{Attested, NotSetUpYet, ProviderName};
use fs_kernel_way::Caller;

/// What the owner source told, as far as it was asked.
#[derive(Default)]
pub(super) enum Owner {
    /// The source is not made yet (it is the first one).
    #[default]
    NotAsked,
    /// The source told who the owner is.
    Told(PersonRef),
    /// The source runs and told no owner (an empty store).
    NoMe,
}

impl Owner {
    /// The answer of the owner source: `None` is "no owner", never an error.
    pub(super) fn heard(told: Option<PersonRef>) -> Self {
        told.map_or(Self::NoMe, Self::Told)
    }

    /// `start` with the owner, if there is one; otherwise unchanged (no owner is made up).
    pub(super) fn handed_to(&self, start: Start) -> Start {
        match self {
            Self::Told(owner) => start.with_owner(owner.clone()),
            Self::NotAsked | Self::NoMe => start,
        }
    }

    /// The door that stands in for `maker`'s module when it needs the owner and there is none; `Ok(None)`: make it.
    ///
    /// # Errors
    /// `InvalidInput`: the module needs the owner, there is none, and its key is no provider name. The start is refused
    /// whole (fail closed): a needing module is never made without an owner, and a stand-in without a name would say a
    /// wrong `hello` provider.
    pub(super) fn stand_in_for(
        &self,
        maker: &dyn Maker,
        key: &str,
    ) -> io::Result<Option<Box<dyn Made>>> {
        if !matches!(self, Self::NoMe) || maker.owner_need() != OwnerNeed::Needs {
            return Ok(None);
        }
        let provider = ProviderName::parse(key).map_err(|_| {
            let why =
                format!("{key} needs the owner, there is none, and {key} is no provider name");
            io::Error::new(io::ErrorKind::InvalidInput, why)
        })?;
        Ok(Some(Box::new(NoOwnerDoor::new(provider))))
    }
}

/// An uninhabited door: the `NotSetUpYet` of a module that is never handed over.
enum Never {}

impl PerConnection for Never {
    fn bootstrap(&mut self, _: &Caller) -> Client {
        match *self {}
    }
}

/// Pattern: Null Object - the door of a module that was not made because the device has no owner.
struct NoOwnerDoor(NotSetUpYet<Never>);

impl NoOwnerDoor {
    fn new(provider: ProviderName) -> Self {
        let door = NotSetUpYet::new(provider);
        door.told(OwnerProblem::NoMe {
            hint: "the owner is not set up yet".to_owned(),
        });
        Self(door)
    }
}

impl PerConnection for NoOwnerDoor {
    fn bootstrap(&mut self, caller: &Caller) -> Client {
        self.0.bootstrap(caller)
    }
}

impl Made for NoOwnerDoor {
    /// The window gets the same refusal as everyone: it is a connection like another, with no seat behind it.
    fn window(&mut self, caller: &Caller, _: Attested) -> Option<Client> {
        Some(self.bootstrap(caller))
    }
}
