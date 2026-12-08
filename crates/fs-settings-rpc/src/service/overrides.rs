//! The person's program rules at the door: what a program may not change globally does not count and is not written.
//!
//! Pattern: Protection Proxy (the part of it that knows the rules) - the answer is `ProgramRules`'; this only asks it. The contract
//! `settings` has no method that carries the rules to a client, so they are held HERE: a client that knows none gains nothing.

use fs_settings::{
    Coded, ProgramRule, ProgramRules, Raw, Scope, SettingCode, SettingKey, Snapshot, keys,
};

/// Pattern: Value Object that owns its rule - the person's rules as the store holds them now.
pub(crate) struct Overrides(ProgramRules);

impl Overrides {
    pub(crate) fn of(rules: ProgramRules) -> Self {
        Self(rules)
    }

    /// Whether a value of a program for `key` counts and may be written.
    fn holds_back(&self, scope: &Scope, key: &SettingKey) -> bool {
        matches!(scope, Scope::Program(_)) && self.0.rule(key) == ProgramRule::GlobalOnly
    }

    /// A write: a new value in a program's part of a key that is changed globally only is `global-only`. Taking a value away
    /// stays possible (a global change removes the program's own one).
    pub(crate) fn admit(
        &self,
        scope: &Scope,
        key: &SettingKey,
        raw: Option<&Raw>,
    ) -> Result<(), Coded<SettingCode>> {
        if raw.is_some() && self.holds_back(scope, key) {
            return Err(Coded::new(SettingCode::GlobalOnly).with_text(keys::KEY, key.as_str()));
        }
        Ok(())
    }

    /// A read: such a value stays stored and is not handed out, so it does not count at the client either.
    pub(crate) fn screen(&self, scope: &Scope, mut snapshot: Snapshot) -> Snapshot {
        snapshot
            .values
            .retain(|key, _| !self.holds_back(scope, key));
        snapshot
    }
}
