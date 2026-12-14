//! What a module adds to "only the owner".
//!
//! Pattern: Template Method (hook) - both answers can only take away; there is no way to say "allow".
//! Extends: `fs_kernel_rights::OwnerOnly`

use fs_kernel_interfaces::module::{Ask, Context, HiddenReason};

use crate::code::RefusalCode;

/// Pattern: Template Method hook - the difference of a module; it is asked only AFTER the owner check passed, and it can
/// only add refusals. Like `RightsRules` it never reads `Context::claimed`.
pub trait OwnerExtra: Send + Sync {
    /// Why the owner may not do `ask`; `None` = nothing to add.
    fn refuse(&self, _ask: &Ask<'_>) -> Option<RefusalCode> {
        None
    }

    /// Why the field `at` is hidden from the owner `who`; `None` = nothing to add.
    fn hide(&self, _who: &Context, _at: &FieldRef<'_>) -> Option<HiddenReason> {
        None
    }
}

/// Pattern: Null Object - a module that differs in nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct Nothing;

impl OwnerExtra for Nothing {}

/// Pattern: Value Object - one field of one record, asked about with [`is_on`](Self::is_on) and
/// [`is_named`](Self::is_named).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldRef<'a> {
    record: &'a str,
    field: &'a str,
}

impl<'a> FieldRef<'a> {
    /// The field `field` of the record `record`, as the contract writes both. Made only here, by [`OwnerOnly`](crate::OwnerOnly),
    /// where the strings of `RightsRules::hidden` come in.
    #[must_use]
    pub(crate) const fn new(record: &'a str, field: &'a str) -> Self {
        Self { record, field }
    }

    /// Whether it is a field of the record `id`.
    #[must_use]
    pub fn is_on(&self, id: &str) -> bool {
        self.record == id
    }

    /// Whether it is the field with the path `path`.
    #[must_use]
    pub fn is_named(&self, path: &str) -> bool {
        self.field == path
    }
}
