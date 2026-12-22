//! The module of ONE installation: its ports and the factory of the capability of each connection.
//!
//! Pattern: Factory Method ([`Ports::installation_owner`]) + Factory per connection ([`OwnerService`]). Deviation: none.
//! Extends: [`PerConnection`] over [`Guarded`].
//!
//! WHO ACTS FOR THE OWNER: every connection of an [`OwnerService`] acts for the one `owner` handed in. It is a PERSON only
//! when the system says its user is the one the service runs as ([`OsUserIsPerson`]); any other caller is a bot, and a bot
//! without a run is refused everything by the door. The socket server of this crate admits only that user in the first
//! place. So: whoever can run a process as the service's OS user can act as the owner (an AI or bot process started as
//! that user included - not prevented here, ADR 0054 open point 1), and nobody else. Nothing a caller sends changes it.

use std::rc::Rc;

use capnp::capability::Client;
use fs_kernel_interfaces::module::ModuleCore;
use fs_kernel_types::PersonRef;

use super::{FixedPerson, Guarded, OsUserIsPerson, Ports};
use crate::transport::PerConnection;
use fs_kernel_way::{Caller, CallerError};

impl Ports {
    /// The ports of a module of one installation: the actor is [`OsUserIsPerson`], every connection acts for `owner`,
    /// everything else stays closed (no permits, no conditions, no owners of other kinds). Read the owner once, at the start.
    #[must_use]
    pub fn installation_owner(owner: PersonRef) -> Self {
        Self::new(OsUserIsPerson, FixedPerson(owner))
    }
}

/// Pattern: Factory per connection - one core behind one [`Guarded`] door with [`Ports::installation_owner`]. It takes no
/// other actor or person source and hands out no run door: a program that needs one builds its [`Guarded`] itself.
pub struct OwnerService<C: ModuleCore> {
    guarded: Guarded<C>,
    refused: Rc<dyn Fn(&CallerError)>,
}

impl<C: ModuleCore> OwnerService<C> {
    /// Serve `core` for the installation of `owner`.
    ///
    /// # Panics
    /// As [`Guarded::new`]: build it inside the `LocalSet` of the program.
    #[must_use]
    pub fn new(core: C, owner: PersonRef) -> Self {
        Self {
            guarded: Guarded::new(core, Ports::installation_owner(owner)),
            refused: Rc::new(|_| {}),
        }
    }

    /// Tell `refused` when the system did not say who is on a connection (it is dropped either way).
    #[must_use]
    pub fn reporting(mut self, refused: impl Fn(&CallerError) + 'static) -> Self {
        self.refused = Rc::new(refused);
        self
    }
}

impl<C: ModuleCore> PerConnection for OwnerService<C> {
    fn bootstrap(&mut self, caller: &Caller) -> Client {
        self.guarded.bootstrap(caller)
    }

    fn refused(&mut self, why: &CallerError) {
        (self.refused)(why);
    }
}
