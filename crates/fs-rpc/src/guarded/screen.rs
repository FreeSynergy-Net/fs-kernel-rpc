//! What of a page of the module leaves the door: the bound of the seat first, then the rules.
//!
//! Pattern: Chain of Responsibility with two fixed links - each can only strike, never add. Deviation: methods of the
//! connection, not objects of their own.

use fs_interfaces::module::{Ask, Context, HiddenField, ModuleCore, Page};

use super::conn::Conn;
use super::{READ_COMMAND, Seat};

impl<M: ModuleCore> Conn<M> {
    /// Whether this seat may be shown `record` at all ([`Seat::shows`]); no seat is shown nothing.
    pub(super) fn seat_shows(&self, record: &str) -> bool {
        self.seat.as_deref().is_some_and(|seat| seat.shows(record))
    }

    /// Fill `may` and `hidden` from the rules. The module lists the commands it offers; the wrapper only strikes out what is
    /// not declared and what the rules refuse, and a hidden field loses its value (nothing leaks through `values`).
    /// Returns whether a record was struck out by the read right.
    pub(super) fn screen(&self, cx: &Context, page: &mut Page) -> bool {
        let rules = self.core.rules();
        let at = (self.clock)();
        // The read right first: a record the rules refuse `form.read` is not in the answer (it is not hidden, it is not there).
        let before = page.records.len();
        // Before the rules: a link between modules is held to the published kinds by the door itself.
        if let Some(published) = self.seat.as_deref().and_then(Seat::bound) {
            published.cut(page);
        }
        page.records.retain(|r| {
            rules
                .may(&Ask::new(cx, READ_COMMAND, Some(&r.id), at))
                .is_allowed()
        });
        let declared = self.core.declared();
        let offered = |c: &str, record: Option<&str>| {
            declared.get(c).is_some() && rules.may(&Ask::new(cx, c, record, at)).is_allowed()
        };
        page.may.retain(|c| offered(c, None));
        for rec in &mut page.records {
            let id = rec.id.clone();
            rec.may.retain(|c| offered(c, Some(&id)));
            let paths: Vec<String> = rec.values.iter().map(|v| v.path.clone()).collect();
            for path in paths {
                if let Some(reason) = rules.hidden(cx, &id, &path) {
                    rec.values.retain(|v| v.path != path);
                    if !rec.hidden.iter().any(|h| h.path == path) {
                        rec.hidden.push(HiddenField::new(&path, reason));
                    }
                }
            }
        }
        page.records.len() < before
    }
}
