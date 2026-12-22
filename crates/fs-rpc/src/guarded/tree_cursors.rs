//! The cursors of the trees of one module: the caller holds a random name, the door holds what it stands for.
//!
//! Pattern: Memento kept by the originator - nothing of the place travels, so a cursor cannot be read, forged or counted
//! with. Deviation: the kept ones are bounded; a dropped one is refused like an unknown one and the caller reads from the
//! start.

use fs_kernel_types::KindName;
use std::cell::RefCell;
use std::collections::VecDeque;

use fs_kernel_interfaces::module::Actor;
use fs_kernel_interfaces::object::{Disclosure, TreeAsk};
use fs_kernel_types::PersonRef;

use super::Seat;

/// The most places ONE asker keeps: an asker who mints more drops their own oldest, not another's.
const PER_ASKER: usize = 1024;
/// The most places the door keeps.
const KEPT: usize = 8192;

/// Pattern: Value Object - who asks: the person, the kind of actor and the run of the seat.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Asker {
    person: PersonRef,
    actor: Actor,
    run: Option<String>,
}

impl Asker {
    pub(super) fn of(seat: &Seat) -> Self {
        let cx = seat.context();
        Self {
            person: cx.person().clone(),
            actor: cx.actor(),
            run: seat.run().map(|run| run.id().to_owned()),
        }
    }
}

/// Pattern: Value Object - the child the next ones come after; `None` inside: from the first one.
#[derive(Default)]
pub(super) struct GoOn(pub(super) Option<String>);

/// Where a cursor goes on: bound to the asker and to everything of the ask that says WHAT is shown.
struct Place {
    name: String,
    asker: Asker,
    kind: KindName,
    node: String,
    form: String,
    asked: Disclosure,
    after: Option<String>,
}

#[derive(Default)]
pub(super) struct TreeCursors(RefCell<VecDeque<Place>>);

impl TreeCursors {
    /// A cursor for the children of `node` that come after the child `after` (`None`: from the first one).
    pub(super) fn keep(
        &self,
        asker: &Asker,
        ask: &TreeAsk,
        node: &str,
        after: Option<&str>,
    ) -> String {
        let name = uuid::Uuid::new_v4().to_string();
        let mut kept = self.0.borrow_mut();
        let own = kept.iter().filter(|p| p.asker == *asker).count();
        if let Some(oldest) = kept
            .iter()
            .position(|p| p.asker == *asker)
            .filter(|_| own >= PER_ASKER)
        {
            kept.remove(oldest);
        }
        if kept.len() >= KEPT {
            kept.pop_front();
        }
        kept.push_back(Place {
            name: name.clone(),
            asker: asker.clone(),
            kind: ask.kind.clone(),
            node: node.to_owned(),
            form: ask.form.clone(),
            asked: ask.asked.clone(),
            after: after.map(str::to_owned),
        });
        name
    }

    /// Where `ask.after` goes on. `None`: not a cursor of this asker and this ask.
    pub(super) fn take_up(&self, asker: &Asker, ask: &TreeAsk) -> Option<GoOn> {
        self.0
            .borrow()
            .iter()
            .find(|p| p.name == ask.after)
            .filter(|p| {
                p.asker == *asker
                    && p.kind == ask.kind
                    && p.node == ask.root
                    && p.form == ask.form
                    && p.asked == ask.asked
            })
            .map(|p| GoOn(p.after.clone()))
    }
}
