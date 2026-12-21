//! The name of a type field, checked once.
//!
//! Pattern: Value Object (parse, don't validate) - a field name is non-empty and has no white space; whether a kind HAS such a field
//! is checked by `ResolvedKind::naming`.

use std::fmt;

/// A field name as a sheet writes it (`title`, `allDay`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FieldName(String);

impl FieldName {
    /// The name `text`; `None` when it is empty or has white space.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        (!text.is_empty() && !text.chars().any(char::is_whitespace)).then(|| Self(text.to_owned()))
    }

    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for FieldName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
