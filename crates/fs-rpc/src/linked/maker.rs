//! The maker of a module and what it makes.
//!
//! Pattern: Abstract Factory in a Registry (`fs_kernel_interfaces::object::Registry<dyn Maker>`, key = provider id). A new module
//! is one new maker; no existing file changes. Deviation: the trait lives here and not in the contract, because what it
//! makes is served through the door [`Guarded`], which is this crate's.

use std::io;
use std::rc::Rc;

use capnp::capability::Client;
use fs_kernel_interfaces::module::ModuleCore;
use fs_kernel_interfaces::object::Keyed;
use fs_kernel_rights::KindSet;
use fs_kernel_types::PersonRef;
use futures::future::LocalBoxFuture;

use super::Start;
use crate::transport::PerConnection;
use crate::{Attested, Guarded, ProviderName, Reader, ReaderList, Redeemer};
use fs_kernel_way::Caller;

/// One file of a module's catalog, compiled in: what an installed module has in its folder (`commands.json`, `forms.json`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CatalogFile {
    /// The file name as in the module folder.
    pub name: &'static str,
    /// The content.
    pub bytes: &'static [u8],
}

impl CatalogFile {
    /// `name` with `bytes` (usually `include_bytes!` of a file inside the crate).
    #[must_use]
    pub const fn new(name: &'static str, bytes: &'static [u8]) -> Self {
        Self { name, bytes }
    }
}

/// Pattern: Value Object - whether a module can run before the device has an owner (no bare `bool`).
///
/// SECURITY: the default of [`Maker::owner_need`] is [`Needs`](Self::Needs), so a maker that says nothing is refused
/// `owner-no-me` when there is no owner; nothing is ever derived from an absent owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum OwnerNeed {
    /// The module acts for the owner (`Start::ports`): without one it is not made and its door refuses `owner-no-me`.
    Needs,
    /// The module works without an owner (it has its own person source, or no person at all): it is made as usual.
    Optional,
}

/// Pattern: Abstract Factory - builds ONE module. The key ([`Keyed`]) is its provider id.
pub trait Maker: Keyed + Send + Sync {
    /// The provider ids this module requires; they are made before it.
    fn needs(&self) -> &[&str];

    /// Whether this module needs the owner of the device. The default fails closed: [`OwnerNeed::Needs`].
    fn owner_need(&self) -> OwnerNeed {
        OwnerNeed::Needs
    }

    /// The kinds this module reads at the modules it needs; the default is none, and then it gets no read link.
    fn reads(&self) -> &KindSet {
        static NOTHING: KindSet = KindSet::NONE;
        &NOTHING
    }

    /// The module's catalog.
    fn catalog(&self) -> &'static [CatalogFile];

    /// Build the module from `start` and nothing else. Runs on the module thread, inside its `LocalSet`, and never waits
    /// for another module.
    fn make(&self, start: Start) -> LocalBoxFuture<'_, io::Result<Box<dyn Made>>>;
}

/// Pattern: Abstract Product - a module that was made. It is the factory of its connections ([`PerConnection`]) as a
/// service is; only the composition root holds it, so only the root makes its seats.
pub trait Made: PerConnection {
    /// The owner of the device, from the module that is the source of persons. The root reads this from the ONE module it
    /// names for it and ignores it everywhere else.
    fn me(&self) -> Option<PersonRef> {
        None
    }

    /// The connection of the WINDOW of the program, whose host attests `attested` ([`Composition::with_window_attested`]). Only
    /// the root calls it, for the one connection of each [`Hold`](crate::Hold), never for a link between modules.
    ///
    /// SECURITY: the default FAILS CLOSED: `None`, no window connection at all (every [`Hold::call`](crate::Hold::call) answers
    /// `NotConnected`), so a door that holds an attestation of its own (a module one above all) and forgets to override this never
    /// hands its seat to the window. A door that serves a window overrides it, as [`Guarded`] does.
    fn window(&mut self, _caller: &Caller, _attested: Attested) -> Option<Client> {
        None
    }

    /// The door other modules redeem proofs at, if the module issues proofs.
    fn redeemable(&self) -> Option<&dyn Redeemable> {
        None
    }

    /// The door other modules read published kinds at, if the module publishes any.
    fn readable(&self) -> Option<&dyn Readable> {
        None
    }

    /// The modules that may read what this module publishes ([`readable`](Self::readable)). The PUBLISHER names them, as
    /// data of its own; the default is nobody, so a holder that is not listed gets no read link even if it declared what it
    /// reads (fails closed). A module that publishes must override this (a door: [`Guarded::readable_by`]).
    fn readers(&self) -> &ReaderList {
        static NOBODY: ReaderList = ReaderList::NONE;
        &NOBODY
    }
}

/// Pattern: Factory Method - the read face another module may get of a door: a [`Reader`].
pub trait Readable {
    /// The read link of the module `held_by` for what it `reads`, over a BOT seat of its own made from `caller`.
    /// Called by the composition root alone.
    fn reader_for(&self, held_by: &ProviderName, reads: &KindSet, caller: &Caller) -> Reader;
}

impl<M: ModuleCore> Readable for Guarded<M> {
    fn reader_for(&self, held_by: &ProviderName, reads: &KindSet, caller: &Caller) -> Reader {
        self.reader(held_by, reads, caller)
    }
}

/// Pattern: Factory Method - the one thing another module may get of a door: a [`Redeemer`].
pub trait Redeemable {
    /// The redeem-only link of the module `held_by`, over a seat of its own made from `caller`: a BOT, whoever the door
    /// calls a person (a link between modules never needs one). Called by the composition root alone.
    fn redeemer_for(&self, held_by: &str, caller: &Caller) -> Redeemer;
}

impl<M: ModuleCore> Redeemable for Guarded<M> {
    fn redeemer_for(&self, held_by: &str, caller: &Caller) -> Redeemer {
        self.redeemer(held_by, self.ports().bot_seat(caller).map(Rc::new))
    }
}

/// A module that is its door and nothing more.
impl<M: ModuleCore> Made for Guarded<M> {
    fn window(&mut self, caller: &Caller, attested: Attested) -> Option<Client> {
        Some(self.connect_window(caller, attested).client)
    }

    fn redeemable(&self) -> Option<&dyn Redeemable> {
        Some(self)
    }

    /// A door that publishes nothing hands out readers that route nothing, and the root drops those.
    fn readable(&self) -> Option<&dyn Readable> {
        Some(self)
    }

    fn readers(&self) -> &ReaderList {
        self.reader_list()
    }
}
