//! The read link a module is handed to a neighbour it needs.
//!
//! Pattern: Protection Proxy over the ONE link standard (`Dispatch`/`Link`) - pages and trees of the published kinds the
//! holder declared, under a BOT seat the OWNER's door made and stamped with the holder's key. Everything else is refused.
//! Deviation: none. The person's rights are never carried over (the seat stands for NOBODY), and nothing dials as the
//! same OS user. The bound to the published kinds is the DOOR's (`published.rs`), not the module's rules.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use std::rc::Rc;

use fs_kernel_interfaces::module::{Applied, ModuleCore, Page, PageQuery, Refusal};
use fs_kernel_interfaces::object::{
    Command, Dispatch, Keyed, Link, Node, Proof, ProofAsk, Redeem, Reply, Sight, TreeAsk,
};
use fs_kernel_rights::{KindSet, RecordKinds};
use fs_kernel_types::KindName;

use super::Guarded;
use super::ReaderList;
use crate::ProviderName;
use fs_kernel_way::Caller;

pub(super) fn refused<'a, T: 'a>(why: &str) -> Reply<'a, T> {
    Box::pin(std::future::ready(Err(Refusal::forbidden(why))))
}

/// Pattern: Protection Proxy - a neighbour's read-only face.
pub struct Reader {
    inner: Box<dyn Link>,
    kinds: KindSet,
}

impl Reader {
    fn reads(&self, kind: &KindName) -> bool {
        self.kinds.holds(kind)
    }

    /// Whether the neighbour publishes nothing the holder reads.
    pub(crate) fn is_empty(&self) -> bool {
        self.kinds.is_empty()
    }
}

impl<M: ModuleCore> Guarded<M> {
    /// The kinds this module publishes to the modules that need it, and which of its records is of which (`records`). The
    /// door strikes every other record from what a neighbour reads, whatever the rules say. The rules must still let a bot
    /// read them (`fs_kernel_rights::PublishedRead`) and the ports must know the profile
    /// [`NeighbourRead`](crate::NeighbourRead). The neighbour's seat stands for a person nobody is: a module that picks
    /// the records of a page by person must give published ones to anybody. Called by the composition root's maker, before
    /// links are handed out. Nothing named = nothing published.
    #[must_use]
    pub fn publishes(mut self, kinds: KindSet, records: impl RecordKinds + 'static) -> Self {
        self.published = self.published.publishing(kinds, records);
        self
    }

    /// Who may read what this module publishes: only the modules listed get a read link from the composition root
    /// ([`Made::readers`](crate::Made::readers)). The default is nobody, so a door that publishes and names no reader is
    /// read by no neighbour. The module's own maker reads the list from the module's data and puts it here.
    #[must_use]
    pub fn readable_by(mut self, readers: ReaderList) -> Self {
        self.published = self.published.with_readers(readers);
        self
    }

    /// The modules [`readable_by`](Self::readable_by) lists.
    #[must_use]
    pub fn reader_list(&self) -> &ReaderList {
        self.published.readers()
    }

    /// The read link of the module `held_by`, for the kinds it `reads` AND this module publishes. ONLY the composition
    /// root calls this, and it hands the link to that module alone. A holder the door does not list
    /// ([`readable_by`](Self::readable_by)) gets an EMPTY link (no kind): no kind, no seat, every ask refused.
    #[must_use]
    pub fn reader(&self, held_by: &ProviderName, reads: &KindSet, caller: &Caller) -> Reader {
        // The door asks its own list: a holder it does not list gets a link that reads nothing (fail closed).
        if !self.published.readers().allows(held_by) {
            return Reader {
                inner: Box::new(self.linked(None)),
                kinds: KindSet::NONE,
            };
        }
        let bound = self.published.meet(reads);
        let kinds = bound.kinds().clone();
        let seat = self
            .ports()
            .neighbour_seat(caller, held_by, bound)
            .map(Rc::new);
        Reader {
            inner: Box::new(self.linked(seat)),
            kinds,
        }
    }
}

impl Keyed for Reader {
    fn key(&self) -> &str {
        self.inner.key()
    }
}

impl Dispatch for Reader {
    fn send(&self, _: Command) -> Reply<'_, Applied> {
        refused("read-only")
    }

    fn page<'a>(&'a self, kind: &'a KindName, query: PageQuery) -> Reply<'a, Page> {
        if !self.reads(kind) {
            return refused("not-read");
        }
        self.inner.page(kind, query)
    }

    fn tree(&self, ask: TreeAsk) -> Reply<'_, Node> {
        if !self.reads(&ask.kind) {
            return refused("not-read");
        }
        self.inner.tree(ask)
    }

    fn prove(&self, _: ProofAsk) -> Reply<'_, Proof> {
        refused("read-only")
    }

    fn redeem(&self, _: Redeem) -> Reply<'_, Sight> {
        refused("read-only")
    }
}

impl Link for Reader {
    fn kinds(&self) -> Vec<KindName> {
        self.kinds.iter().cloned().collect()
    }
}
