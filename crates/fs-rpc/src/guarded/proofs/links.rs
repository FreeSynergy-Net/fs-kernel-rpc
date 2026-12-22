//! The linked links to a guarded module: owner and caller in one process.
//!
//! Pattern: Proxy (the in-process twin of the Remote Proxy), two objects - [`Linked`], the program's own way to the
//! module, and [`Redeemer`], the way another module is handed, which can ONLY redeem. Deviation: a module's link is not a
//! full `Link` to the owner in disguise: it never carries the person's rights into another module (no seat forwarding).

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use std::rc::Rc;

use fs_kernel_interfaces::module::kinds;
use fs_kernel_interfaces::module::{Applied, ModuleCore, Page, PageQuery, Refusal, TargetType};
use fs_kernel_interfaces::object::{
    Command, Dispatch, Keyed, Link, Node, Proof, ProofAsk, Redeem, Reply, Sight, TreeAsk,
};
use fs_kernel_types::{CheckedName as _, KindName};

use super::super::conn_state::Conn;
use super::super::{Guarded, Seat};
use super::door::Proofs;
use super::sees::Beside;

fn refused<'a, T: 'a>(refusal: Refusal) -> Reply<'a, T> {
    Box::pin(std::future::ready(Err(refusal)))
}

/// Pattern: Proxy - the program's own link: commands, pages and trees through the SAME door as a socket connection, and
/// proofs for its asker. It redeems nothing (it has no module identity).
pub struct Linked<M: ModuleCore> {
    conn: Conn<M>,
    proofs: Rc<Proofs>,
    key: String,
    kinds: Vec<KindName>,
}

/// Pattern: Protection Proxy - the link a module is handed at its start, stamped with ITS provider key by the
/// composition root. It redeems and does nothing else.
pub struct Redeemer {
    proofs: Rc<Proofs>,
    held_by: String,
    seat: Option<Rc<Seat>>,
    key: String,
}

impl<M: ModuleCore> Guarded<M> {
    /// The linked link of one connection ([`Ports::seat`](crate::Ports::seat)). The security rule of
    /// `fs_kernel_interfaces::object::Link`: whatever fronts an unproven sender gets a link of its own. `None`: refused
    /// everything.
    #[must_use]
    pub fn linked(&self, seat: Option<Rc<Seat>>) -> Linked<M> {
        let declared = self.core.declared();
        let mut kinds = self.proofs.kinds();
        kinds.extend(
            declared
                .keys()
                .filter_map(|key| declared.get(key))
                .map(|facts| facts.kind.clone()),
        );
        kinds.sort();
        kinds.dedup();
        Linked {
            conn: self.conn(seat),
            proofs: self.proofs.clone(),
            key: self.core.provider().to_owned(),
            kinds,
        }
    }

    /// The link the module `held_by` (its provider key) redeems proofs over. ONLY the composition root calls this, and
    /// it hands the link to that module alone: the link IS the identity (rule 6). A seat of a run, or none, redeems
    /// nothing.
    #[must_use]
    pub fn redeemer(&self, held_by: &str, seat: Option<Rc<Seat>>) -> Redeemer {
        Redeemer {
            proofs: self.proofs.clone(),
            held_by: held_by.to_owned(),
            seat,
            key: self.core.provider().to_owned(),
        }
    }
}

#[cfg(test)]
impl Redeemer {
    /// Who the seat of this link is.
    pub(crate) fn actor(&self) -> Option<fs_kernel_interfaces::module::Actor> {
        self.seat.as_deref().map(|seat| seat.context().actor())
    }

    /// The program the seat of this link is attested as (none for a link between modules).
    pub(crate) fn program(&self) -> Option<fs_kernel_interfaces::module::ProgramName> {
        self.seat
            .as_deref()
            .and_then(|seat| seat.context().program().cloned())
    }
}

impl<M: ModuleCore> Keyed for Linked<M> {
    fn key(&self) -> &str {
        &self.key
    }
}

impl<M: ModuleCore> Dispatch for Linked<M> {
    /// The proofs go to the door BESIDE the invocation: what is stamped, and so everything a module can store, log or
    /// replay, never holds one. Kind, activity and trail come from the declaration and the seat, as over a socket.
    fn send(&self, mut command: Command) -> Reply<'_, Applied> {
        let beside = Beside::of(std::mem::take(&mut command.proofs));
        Box::pin(self.conn.write(command.what, true, beside))
    }

    /// The kind is the type of what is read: it names the type of the ask, and a type the ask names itself must be the same
    /// (fails closed), so a form key two types share never answers with the records of the other one.
    fn page<'a>(&'a self, kind: &'a KindName, mut query: PageQuery) -> Reply<'a, Page> {
        let of_kind = TargetType::parse(kind.as_str());
        match (&query.source_type, of_kind) {
            (Some(named), Some(kind)) if *named != kind => {
                return refused(Refusal::saying(
                    &kinds::UNKNOWN_FORM,
                    "the type of the ask is not the kind read",
                ));
            }
            (None, kind) => query.source_type = kind,
            _ => {}
        }
        Box::pin(self.conn.read_page(query))
    }

    /// The door's own tree, the same function as over a socket.
    fn tree(&self, ask: TreeAsk) -> Reply<'_, Node> {
        Box::pin(self.conn.read_tree(ask))
    }

    fn prove(&self, ask: ProofAsk) -> Reply<'_, Proof> {
        Box::pin(self.conn.prove(&self.proofs, ask))
    }
}

impl<M: ModuleCore> Link for Linked<M> {
    fn kinds(&self) -> Vec<KindName> {
        self.kinds.clone()
    }
}

impl Keyed for Redeemer {
    fn key(&self) -> &str {
        &self.key
    }
}

impl Dispatch for Redeemer {
    fn send(&self, _command: Command) -> Reply<'_, Applied> {
        refused(Refusal::forbidden("redeem-only"))
    }

    fn page<'a>(&'a self, _kind: &'a KindName, _query: PageQuery) -> Reply<'a, Page> {
        refused(Refusal::forbidden("redeem-only"))
    }

    fn tree(&self, _ask: TreeAsk) -> Reply<'_, Node> {
        refused(Refusal::forbidden("redeem-only"))
    }

    fn redeem(&self, redeem: Redeem) -> Reply<'_, Sight> {
        let answer = self
            .proofs
            .redeem(&self.held_by, self.seat.as_deref(), &redeem);
        Box::pin(std::future::ready(answer))
    }
}

impl Link for Redeemer {
    fn kinds(&self) -> Vec<KindName> {
        self.proofs.kinds()
    }
}
