//! Where a way listens or is reached: ONE value, made by the way.
//!
//! Pattern: Value Object - equal by its text, never changed. The text is the way's own (a socket path, a pipe name); only the
//! way that made it reads it, so the closed set of kinds has its ONE `match` inside that way's file (§7a.2). The constructor is
//! `pub` for the way crates only (a caller must get an address from `Way::address`; the promise is checked at step (b), card K1).

use std::fmt;

/// The place of one way: made by [`Way::address`](super::Way::address), handed back to the same way.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct WayAddress(String);

impl WayAddress {
    /// An address of a way, from the text only that way understands. `pub` for way crates ONLY: a program never calls it, it takes
    /// the address from [`Way::address`](super::Way::address).
    #[must_use]
    pub fn of_way(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// The text, for the way that made it (and for logs).
    #[must_use]
    pub fn text(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for WayAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
