//! What of a page of the module leaves the door: the bound of the seat first, then the rules.
//!
//! Pattern: Chain of Responsibility with two fixed links - each can only strike, never add. Deviation: methods of the
//! connection, not objects of their own.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_kernel_interfaces::module::{
    Actor, Ask, Context, HiddenField, HiddenReason, ModuleCore, Page, Refusal,
};

use super::conn_state::Conn;
use super::ruled::passes;
use super::{READ_COMMAND, Seat};

impl<M: ModuleCore> Conn<M> {
    /// Whether this seat may be shown `record` at all ([`Seat::shows`]); no seat is shown nothing.
    pub(super) fn seat_shows(&self, record: &str) -> bool {
        self.seat.as_deref().is_some_and(|seat| seat.shows(record))
    }

    /// Fill `may` and `hidden` from the rules. The module lists the commands it offers; the wrapper only strikes out what is
    /// not declared and what the rules refuse, and a hidden field loses its value (nothing leaks through `values`).
    /// Returns whether a record was struck out by the read right.
    pub(super) fn screen(&self, cx: &Context, form: &str, page: &mut Page) -> bool {
        let rules = self.core.rules();
        let at = self.clock.now();
        // The read right first: a record the rules refuse `form.read` is not in the answer (it is not hidden, it is not there).
        let before = page.records.len();
        // Before the rules: a link between modules is held to the published kinds by the door itself.
        if let Some(published) = self.seat.as_deref().and_then(Seat::bound) {
            published.cut(page);
        }
        page.records
            .retain(|r| passes(rules, &Ask::new(cx, READ_COMMAND, Some(&r.id), at)));
        let declared = self.core.declared();
        let offered = |c: &str, record: Option<&str>| {
            declared.get(c).is_some() && passes(rules, &Ask::new(cx, c, record, at))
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
        self.drop_secrets(form, page);
        page.records.len() < before
    }

    /// An AI seat is shown no secret field: the value is struck and the field is said hidden (`sensitive`), a floor that no
    /// profile and no rule of the module lifts. Any other seat: nothing is struck here.
    fn drop_secrets(&self, form: &str, page: &mut Page) {
        if self.seat.as_deref().is_none_or(|seat| seat.ai().is_none()) {
            return;
        }
        for rec in &mut page.records {
            let secret: Vec<String> = rec
                .values
                .iter()
                .filter(|v| self.ports.secret_marks.secret(form, &v.path))
                .map(|v| v.path.clone())
                .collect();
            for path in secret {
                rec.values.retain(|v| v.path != path);
                if !rec.hidden.iter().any(|h| h.path == path) {
                    rec.hidden
                        .push(HiddenField::new(&path, HiddenReason::Sensitive));
                }
            }
        }
    }
}

impl<M: ModuleCore> Conn<M> {
    /// `forbidden` `hidden-field`: a Bot (an AI seat, a run, a module seat; anything but a person in person) names in a filter a
    /// field the rules of the module hide from it. A person in person is not refused: for them a hidden field only has no fact, so
    /// the leaf keeps no record (the W rows). The
    /// rules are asked with no record (`""`), so a rule that hides a field for every record of this asker is caught here and
    /// the rest stay cut per record by the sieve (a hidden field has no fact, so the leaf answers `Open` and keeps nothing).
    pub(super) fn refuse_hidden_fields(
        &self,
        cx: &Context,
        fields: &[&str],
    ) -> Result<(), Refusal> {
        let rules = self.core.rules();
        if matches!(cx.actor(), Actor::Person) {
            return Ok(());
        }
        if fields.iter().any(|f| rules.hidden(cx, "", f).is_some()) {
            return Err(Refusal::forbidden("hidden-field"));
        }
        Ok(())
    }
}
