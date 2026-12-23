//! The closed set of second places a way makes for a server.
//!
//! Pattern: Value Object (a closed word) - what a caller may ask [`Way::companion`](crate::Way::companion) for is one of these
//! words, never free text, so a caller cannot invent a place and a new part is a new word that every way answers (§7a.2).

/// One part of a server that has a place of its own next to the work address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CompanionPart {
    /// The sign of life, answered by a thread of its own, so a work thread that blocks does not silence it.
    Beat,
    /// The lease file of a server (who runs, since when).
    Lease,
    /// The log file of a server.
    Log,
}

impl CompanionPart {
    /// The word of the part, for the way that makes the place (a suffix, a file or pipe name part).
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Beat => "beat",
            Self::Lease => "lease",
            Self::Log => "log",
        }
    }
}
