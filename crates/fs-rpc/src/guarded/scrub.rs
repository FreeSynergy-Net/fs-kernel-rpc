//! What a refusal with a conflict may tell the asker: the values of the fields and the origin of the change in between.
//!
//! Pattern: Decorator over a refusal of the module - it only empties, never adds. Deviation: a method of the connection,
//! not a second object.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_kernel_interfaces::module::{Context, ModuleCore, Origin, Refusal};

use super::conn_state::Conn;
use super::hub::hears_of;

impl<M: ModuleCore> Conn<M> {
    /// A conflict names the current value of a field: a field this person may not see is emptied (a right to change is not a right to see).
    /// Fail closed: `current` is emptied if the module did not name the record of the field (`FieldClash::record` empty), or if the field is
    /// hidden on that record, on `by.object` or on the record of the call (`None` at `revert`, which has no record argument). Every check can
    /// only empty more, never open.
    /// The change that came in between (`by`) is told like a change of `changes`: its origin only to who hears of its record
    /// ([`hears_of`]); a `by` that names no record is heard of by nobody.
    pub(super) fn scrub(
        &self,
        cx: &Context,
        mut refusal: Refusal,
        record: Option<&str>,
    ) -> Refusal {
        if let Some(conflict) = refusal.clash_mut() {
            let rules = self.core.rules();
            let object = &conflict.by.object;
            if object.is_empty() || !hears_of(rules, cx, object, self.clock.now()) {
                conflict.by.origin = Origin::new("", "", "", "");
            }
            for clash in &mut conflict.fields {
                let hidden_on = |r: &str| rules.hidden(cx, r, &clash.path).is_some();
                if clash.record.is_empty()
                    || hidden_on(&clash.record)
                    || hidden_on(&conflict.by.object)
                    || record.is_some_and(hidden_on)
                {
                    clash.current.clear();
                }
            }
        }
        refusal
    }
}
