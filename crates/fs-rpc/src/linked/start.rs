//! The start value: everything a module core may use, built by the composition root.
//!
//! Pattern: Parameter Object, grown as a Builder - the same shape in a service binary (way `process`) and in a binary that
//! links modules in (way `linked`). A core takes nothing from its process: no environment variable, no user id, no static.
//!
//! SECURITY: a start value is made by a composition root and by nobody a module serves: nothing a caller sends is in it.
//! It holds no seat and no profile. Without an owner and an actor source it fails closed (no ports, every caller a bot).

use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use fs_interfaces::object::Router;
use fs_types::PersonRef;

use crate::clock::{Clock, system_clock};
use crate::transport::Caller;
use crate::{ActorOfConnection, FixedPerson, PersonOfConnection, Ports, Serving, Stop, Underway};

/// Pattern: Parameter Object - what one module is handed at its start. One value per module, never shared by two.
#[must_use]
pub struct Start {
    data: PathBuf,
    actor: Rc<dyn ActorOfConnection>,
    owner: Option<PersonRef>,
    clock: Clock,
    stop: Stop,
    underway: Underway,
    owners: Rc<Router>,
}

impl Start {
    /// A module with the data folder `data`; `actor` says who on a connection is a person (a root that has no answer gives
    /// [`AllBots`](crate::AllBots)). No owner, no owners of other kinds, the clock of the system, a stop and a work registry of its own.
    pub fn new(data: impl Into<PathBuf>, actor: impl ActorOfConnection + 'static) -> Self {
        Self {
            data: data.into(),
            actor: Rc::new(actor),
            owner: None,
            clock: system_clock(),
            stop: Stop::new(),
            underway: Underway::new(),
            owners: Rc::default(),
        }
    }

    /// The owner of the device, ready: a core never waits for another module to learn it.
    pub fn with_owner(mut self, owner: PersonRef) -> Self {
        self.owner = Some(owner);
        self
    }

    /// Another "now".
    pub fn with_clock(mut self, clock: Clock) -> Self {
        self.clock = clock;
        self
    }

    /// The stop and the work under way of whoever ends this module: it waits on exactly this `underway`.
    pub fn with_ending(mut self, stop: Stop, underway: Underway) -> Self {
        self.stop = stop;
        self.underway = underway;
        self
    }

    /// [`with_ending`](Self::with_ending) of a service binary: those of its [`Serving`].
    pub fn with_serving(self, serving: &Serving) -> Self {
        self.with_ending(serving.stop.clone(), serving.underway.clone())
    }

    /// Where the DOOR of this module redeems proofs, per kind. A linked root adds one [`Redeemer`](crate::Redeemer) per
    /// needed module (it can only redeem), never the other module's [`Linked`](crate::Linked): a module does not carry the
    /// person's rights into another one. The router goes into the ports ([`ports`](Self::ports)); the core cannot read it
    /// and never redeems.
    pub fn with_owners(mut self, owners: Router) -> Self {
        self.owners = Rc::new(owners);
        self
    }

    /// The data folder of this module. The module passes it through [`prepare_data_dir`](crate::prepare_data_dir).
    #[must_use]
    pub fn data(&self) -> &Path {
        &self.data
    }

    /// The owner of the device. `None` only for the module that is the source of persons.
    #[must_use]
    pub fn owner(&self) -> Option<&PersonRef> {
        self.owner.as_ref()
    }

    /// "Now".
    #[must_use]
    pub fn clock(&self) -> Clock {
        self.clock.clone()
    }

    /// The stop of this module.
    #[must_use]
    pub fn stop(&self) -> Stop {
        self.stop.clone()
    }

    /// Where the module hands every write of more than one step ([`Underway::run_to_end`]); never one of its own.
    #[must_use]
    pub fn underway(&self) -> Underway {
        self.underway.clone()
    }

    /// The ports of a door: actor and clock of the root, every connection acts for the owner of the start value, and the
    /// closed defaults for everything else (no permits). With them the door redeems at the owners of the start value.
    ///
    /// # Errors
    /// `NotFound`: the root gave no owner.
    pub fn ports(&self) -> io::Result<Ports> {
        let owner = self.owner.clone().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "the start value has no owner")
        })?;
        Ok(self.ports_with(FixedPerson(owner)))
    }

    /// [`ports`](Self::ports) with the module's own person source: for the module that IS the source of persons.
    #[must_use]
    pub fn ports_with(&self, person: impl PersonOfConnection + 'static) -> Ports {
        let (actor, clock) = (self.actor.clone(), self.clock.clone());
        let mut ports = Ports::new(move |caller: &Caller| actor.actor(caller), person)
            .with_clock(move || clock());
        ports.owners = self.owners.clone();
        ports
    }
}
