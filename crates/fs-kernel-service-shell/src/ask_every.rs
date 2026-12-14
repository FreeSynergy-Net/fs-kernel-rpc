//! How often a service that waits for "me" asks its owner source.
//!
//! Pattern: Value Object - the shipped default is data (`data/owner_watch.toml`), read once at the edge, never a number in code.

use std::fmt;
use std::time::Duration;

/// The shipped default, as data.
const SHIPPED: &str = include_str!("../data/owner_watch.toml");

/// Pattern: Value Object - how often the owner source is asked: while "me" is missing, and (optionally) after it was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AskEvery {
    while_waiting: Duration,
    after_found: Option<Duration>,
}

/// Why a file of asking times is not usable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AskEveryProblem {
    /// The text is not TOML.
    NotToml,
    /// A word is missing or is not a whole number of seconds (the word is named).
    NotSeconds(&'static str),
    /// `while_waiting` is 0: a service that never asks never finds "me".
    NeverAsks,
}

impl fmt::Display for AskEveryProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotToml => f.write_str("the asking times are not TOML"),
            Self::NotSeconds(word) => write!(f, "`{word}` is not a whole number of seconds"),
            Self::NeverAsks => f.write_str("`while_waiting` must be above 0"),
        }
    }
}

impl std::error::Error for AskEveryProblem {}

impl AskEvery {
    /// These times: `after_found` `None` = never asks again once "me" is found.
    #[must_use]
    pub fn new(while_waiting: Duration, after_found: Option<Duration>) -> Self {
        Self {
            while_waiting,
            after_found,
        }
    }

    /// The shipped default (`data/owner_watch.toml`).
    ///
    /// # Errors
    /// The file is not the shape it documents (`while_waiting` must be above 0); a test holds the shipped one.
    pub fn shipped() -> Result<Self, AskEveryProblem> {
        Self::read(SHIPPED)
    }

    /// Read asking times from TOML text.
    ///
    /// # Errors
    /// [`AskEveryProblem`]: not TOML, a word that is not seconds, or `while_waiting = 0`.
    pub fn read(text: &str) -> Result<Self, AskEveryProblem> {
        let table: toml::Table = text.parse().map_err(|_| AskEveryProblem::NotToml)?;
        let seconds = |word: &'static str| {
            table
                .get(word)
                .and_then(toml::Value::as_integer)
                .and_then(|n| u64::try_from(n).ok())
                .map(Duration::from_secs)
                .ok_or(AskEveryProblem::NotSeconds(word))
        };
        let while_waiting = seconds("while_waiting")?;
        if while_waiting.is_zero() {
            return Err(AskEveryProblem::NeverAsks);
        }
        let after_found = Some(seconds("after_found")?).filter(|t| !t.is_zero());
        Ok(Self::new(while_waiting, after_found))
    }

    /// The pause between two asks while "me" is missing.
    #[must_use]
    pub fn while_waiting(&self) -> Duration {
        self.while_waiting
    }

    /// The pause between two asks after "me" was found; `None` = never asks again.
    #[must_use]
    pub fn after_found(&self) -> Option<Duration> {
        self.after_found
    }
}

#[cfg(test)]
mod tests {
    use super::{AskEvery, AskEveryProblem};
    use std::time::Duration;

    #[test]
    fn the_shipped_file_is_well_formed() {
        let every = AskEvery::shipped().expect("the shipped file reads");
        assert!(!every.while_waiting().is_zero());
        assert!(every.after_found().is_some());
    }

    #[test]
    fn zero_after_found_means_never_and_zero_waiting_is_refused() {
        let never = AskEvery::read("while_waiting = 3\nafter_found = 0").unwrap();
        assert_eq!(never, AskEvery::new(Duration::from_secs(3), None));
        assert_eq!(
            AskEvery::read("while_waiting = 0\nafter_found = 5"),
            Err(AskEveryProblem::NeverAsks)
        );
        assert_eq!(AskEvery::read("{"), Err(AskEveryProblem::NotToml));
        assert_eq!(
            AskEvery::read("while_waiting = -1\nafter_found = 5"),
            Err(AskEveryProblem::NotSeconds("while_waiting"))
        );
        assert_eq!(
            AskEvery::read("while_waiting = 1"),
            Err(AskEveryProblem::NotSeconds("after_found"))
        );
    }
}
