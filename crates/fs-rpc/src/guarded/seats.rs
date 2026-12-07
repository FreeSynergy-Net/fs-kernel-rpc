//! Which connections this process seated: the ledger a stamp is checked against.
//!
//! Pattern: Registry (ledger of issued seats) asked by a Guard Clause - `Ports::seat` writes it, the generic core
//! ([`Handled`](crate::handled::Handled)) reads it before it stamps.

use std::cell::RefCell;

use fs_interfaces::module::Link;

/// Pattern: Registry (ledger) - the marks of the connections [`Ports::seat`](super::Ports::seat) made and that still live.
/// A context is "from a seat" exactly when its mark is in here: a context built by hand, also over a `Connection` its
/// builder made itself, is not. Nothing outside this crate can write it.
#[derive(Debug, Default)]
pub(crate) struct Seats(RefCell<Vec<Link>>);

impl Seats {
    /// Note the connection of a new seat; marks of ended connections are dropped on the way.
    pub(crate) fn note(&self, link: Link) {
        let mut all = self.0.borrow_mut();
        all.retain(Link::living);
        all.push(link);
    }

    /// Whether `link` is the mark of a seat made through these ports whose connection still lives.
    pub(crate) fn made(&self, link: &Link) -> bool {
        link.living() && self.0.borrow().iter().any(|seat| seat.same(link))
    }
}
