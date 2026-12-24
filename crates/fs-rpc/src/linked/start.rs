//! The start value: everything a module core may use, built by the composition root.
//!
//! Pattern: Parameter Object, grown as a Builder - the same shape in a service binary (way `process`) and in a binary that
//! links modules in (way `linked`). A core takes nothing from its process: no environment variable, no user id, no static.
//! What it needs of that the root hands in here (the user: [`Start::self_caller`]).
//!
//! SECURITY: a start value is made by a composition root and by nobody a module serves: nothing a caller sends is in it.
//! It holds no seat and no profile. Without an owner and an actor source it fails closed (no ports, every caller a bot).
//!
//! The vault door ([`Start::with_vault_door`]) is a capability of the same kind: made by the root, never asked for by a module, and
//! without the root's word it is [`NoVaultAccess`], so a start without it fails closed. A seat of an AI front, an MCP front or a run is
//! never given one: a seat is made from [`Ports`], which has no door, and the linked root passes [`NoVaultAccess`] to every module.
//!
//! The self caller is READ by whoever holds the start value: the root that built it and the maker it is handed to (every
//! module of a linked root that names its user). It goes into no [`Ports`], no seat and no door, so no connection reaches it.

use std::io;

use std::rc::Rc;

use fs_kernel_interfaces::object::Router;
use fs_kernel_interfaces::vault::{NoVaultAccess, VaultAccess};
use fs_kernel_types::PersonRef;

use std::sync::Arc;

use fs_kernel_types::Clock;

use crate::clock::system_clock;
use crate::{ActorOfConnection, FixedPerson, PersonOfConnection, Ports, Serving, Stop, Underway};
use fs_kernel_way::Caller;

/// Pattern: Parameter Object - what one module is handed at its start. One value per module, never shared by two.
#[must_use]
pub struct Start {
    data: fs_kernel_trusted_path::PrivateDataDir,
    actor: Rc<dyn ActorOfConnection>,
    owner: Option<PersonRef>,
    clock: Arc<dyn Clock>,
    stop: Stop,
    underway: Underway,
    owners: Rc<Router>,
    neighbours: Rc<Router>,
    self_caller: Option<Caller>,
    vault_door: Rc<dyn VaultAccess>,
}

impl Start {
    /// A module with the private data folder `data`; `actor` says who on a connection is a person (a root that has no answer gives
    /// [`AllBots`](crate::AllBots)). No owner, no owners of other kinds, the clock of the system, a stop and a work registry of its own.
    pub fn new(
        data: fs_kernel_trusted_path::PrivateDataDir,
        actor: impl ActorOfConnection + 'static,
    ) -> Self {
        Self {
            data,
            actor: Rc::new(actor),
            owner: None,
            clock: system_clock(),
            stop: Stop::new(),
            underway: Underway::new(),
            owners: Rc::default(),
            neighbours: Rc::default(),
            self_caller: None,
            vault_door: Rc::new(NoVaultAccess),
        }
    }

    /// The caller of the user who runs this program, for a module that asks about ITSELF at its start (the source of
    /// persons creating "me"). Handed in by the composition root alone; it names a caller and grants nothing - who is a
    /// person stays the answer of the actor object.
    pub fn with_self_caller(mut self, caller: Caller) -> Self {
        self.self_caller = Some(caller);
        self
    }

    /// The vault door of this module: the `VaultAccess` of the ONE connection the host introduced for it (`Vault.introduce`).
    /// Handed in by the composition root alone (Factory Method, a third kind of link beside owners and neighbours); a module
    /// never connects to the vault itself. Without this call the door is [`NoVaultAccess`].
    ///
    /// SECURITY: the door is for the module of a program a person runs. The root never hands one to a seat of an AI front, an
    /// MCP front or a run, and never to a workflow step or a description: they hold [`NoVaultAccess`]. Even a real door asks the
    /// stamp of every call (`HostVaultAccess`), so a bot or run stamp is refused where only a person may act.
    pub fn with_vault_door(mut self, door: Rc<dyn VaultAccess>) -> Self {
        self.vault_door = door;
        self
    }

    /// The vault door of [`with_vault_door`](Self::with_vault_door); [`NoVaultAccess`] when the root gave none.
    #[must_use]
    pub fn vault_door(&self) -> Rc<dyn VaultAccess> {
        self.vault_door.clone()
    }

    /// The owner of the device, ready: a core never waits for another module to learn it.
    pub fn with_owner(mut self, owner: PersonRef) -> Self {
        self.owner = Some(owner);
        self
    }

    /// Another "now".
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    /// The stop and the work under way of whoever ends this module: it waits on exactly this `underway`.
    pub fn with_ending(mut self, stop: Stop, underway: Underway) -> Self {
        self.stop = stop;
        self.underway = underway;
        self
    }

    /// [`with_ending`](Self::with_ending) of a service binary: those of its [`Serving`]. A service runs as its user, so the
    /// self caller is [`own_user_id`] unless the root said one; where the system does not say it, there is none.
    pub fn with_serving(mut self, serving: &Serving) -> Self {
        self.self_caller = self.self_caller.or_else(fs_kernel_way::own_caller);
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

    /// What the CORE of this module reads of others, per kind: a linked root adds one [`Reader`](crate::Reader) per needed
    /// module that publishes a kind this one reads. Empty unless a root says more.
    pub fn with_neighbours(mut self, neighbours: Router) -> Self {
        self.neighbours = Rc::new(neighbours);
        self
    }

    /// The read links of [`with_neighbours`](Self::with_neighbours).
    #[must_use]
    pub fn neighbours(&self) -> Rc<Router> {
        self.neighbours.clone()
    }

    /// The data folder of this module, already checked private ([`fs_kernel_trusted_path::PrivateDataDir`]).
    #[must_use]
    pub fn data(&self) -> &fs_kernel_trusted_path::PrivateDataDir {
        &self.data
    }

    /// Who this program runs for, as a caller ([`with_self_caller`](Self::with_self_caller)); a module asks its own actor
    /// source and door with it and never makes an id up. `None`: the root said nothing, and the module does nothing that
    /// needs a person.
    #[must_use]
    pub fn self_caller(&self) -> Option<&Caller> {
        self.self_caller.as_ref()
    }

    /// The owner of the device. `None`: the root gave none, as for the module that is the source of persons or a service
    /// whose declaration says its owner is optional; [`ports`](Self::ports) then fails.
    #[must_use]
    pub fn owner(&self) -> Option<&PersonRef> {
        self.owner.as_ref()
    }

    /// "Now".
    #[must_use]
    pub fn clock(&self) -> Arc<dyn Clock> {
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
        let mut ports =
            Ports::new(move |caller: &Caller| actor.actor(caller), person).with_clock(clock);
        ports.owners = self.owners.clone();
        ports
    }
}
