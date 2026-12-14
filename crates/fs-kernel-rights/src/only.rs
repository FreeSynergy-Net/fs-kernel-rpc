//! Only the listed commands pass.
//!
//! Pattern: Specification - a set of command keys that says whether a question is one of them.
//! Extends: `fs_kernel_rights::OwnerOnly`

use std::collections::BTreeSet;

use fs_kernel_interfaces::module::Ask;

use crate::code::{READ_ONLY, RefusalCode};
use crate::extra::OwnerExtra;

/// Pattern: Value Object - command keys of the contract (`form.read`, `capture.list`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommandSet(BTreeSet<Box<str>>);

impl CommandSet {
    /// The set of `keys`; each is taken as written, nothing is a pattern.
    #[must_use]
    pub fn of<'a>(keys: impl IntoIterator<Item = &'a str>) -> Self {
        Self(keys.into_iter().map(Box::from).collect())
    }

    /// Whether the command of `ask` is one of the set.
    #[must_use]
    pub fn holds(&self, ask: &Ask<'_>) -> bool {
        self.0.contains(ask.command)
    }
}

/// Pattern: Specification - only the listed commands pass, every other one is `read-only` (fail closed: a command added to
/// a core without being listed here cannot reach it).
#[derive(Clone, Debug)]
pub struct OnlyCommands(CommandSet);

impl OnlyCommands {
    /// Only the commands of `set`.
    #[must_use]
    pub fn new(set: CommandSet) -> Self {
        Self(set)
    }
}

impl OwnerExtra for OnlyCommands {
    fn refuse(&self, ask: &Ask<'_>) -> Option<RefusalCode> {
        (!self.0.holds(ask)).then_some(READ_ONLY)
    }
}
