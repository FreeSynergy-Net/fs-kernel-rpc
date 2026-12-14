//! How often the owner source is asked.
//!
//! Pattern: Value Object - the shipped default is data (`data/owner_watch.toml`), read once at the edge; the code never invents one.

use std::fmt;
use std::time::Duration;

/// The shipped file.
const SHIPPED: &str = include_str!("../data/owner_watch.toml");

/// Pattern: Value Object - the windows between two asks of the owner source: while "me" is awaited, and (optionally) after it was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AskEvery {
    while_waiting: Duration,
    after_found: Option<Duration>,
}

/// Why a file of ask times is not usable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AskEveryProblem {
    /// It is not TOML.
    NotToml(String),
    /// A key is missing, or is not a whole number of seconds (0 or more).
    Key(&'static str),
    /// `while_waiting` is 0: the service would ask without a pause.
    NoPause,
}

impl fmt::Display for AskEveryProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotToml(why) => write!(f, "the ask times are not TOML: {why}"),
            Self::Key(key) => write!(f, "the ask times need `{key}` as whole seconds"),
            Self::NoPause => f.write_str("`while_waiting` must be above 0"),
        }
    }
}

impl std::error::Error for AskEveryProblem {}

impl AskEvery {
    /// The shipped default (`data/owner_watch.toml`, parsed on every call; it is tiny). A broken shipped file is a test
    /// failure: the code has no number of its own to fall back to.
    ///
    /// # Errors
    /// The file is not the shape of the shipped one (`while_waiting` must be above 0).
    pub fn shipped() -> Result<Self, AskEveryProblem> {
        Self::read(SHIPPED)
    }

    /// The times of a file of the shipped shape.
    ///
    /// # Errors
    /// `text` is not TOML, a key is missing or not whole seconds, or `while_waiting` is 0.
    pub fn read(text: &str) -> Result<Self, AskEveryProblem> {
        let table: toml::Table = text
            .parse()
            .map_err(|e: toml::de::Error| AskEveryProblem::NotToml(e.message().to_owned()))?;
        let seconds = |key: &'static str| {
            table
                .get(key)
                .and_then(toml::Value::as_integer)
                .and_then(|n| u64::try_from(n).ok())
                .map(Duration::from_secs)
                .ok_or(AskEveryProblem::Key(key))
        };
        let (waiting, found) = (seconds("while_waiting")?, seconds("after_found")?);
        if waiting.is_zero() {
            return Err(AskEveryProblem::NoPause);
        }
        Ok(Self::new(waiting, (!found.is_zero()).then_some(found)))
    }

    /// Windows of your own (the tests use tiny ones). `after_found` `None` = never ask again once "me" is found.
    #[must_use]
    pub fn new(while_waiting: Duration, after_found: Option<Duration>) -> Self {
        Self {
            while_waiting,
            after_found,
        }
    }

    /// The pause between two asks while "me" is awaited.
    #[must_use]
    pub fn while_waiting(&self) -> Duration {
        self.while_waiting
    }

    /// The pause between two asks after "me" was found; `None`: never ask again.
    #[must_use]
    pub fn after_found(&self) -> Option<Duration> {
        self.after_found
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{AskEvery, AskEveryProblem};

    #[test]
    fn the_shipped_file_is_well_formed_and_says_what_the_design_says() {
        let shipped = AskEvery::shipped().expect("a broken shipped file is a test failure");
        assert_eq!(shipped.while_waiting(), Duration::from_secs(2));
        assert_eq!(shipped.after_found(), Some(Duration::from_secs(60)));
    }

    #[test]
    fn zero_after_found_means_never_and_zero_while_waiting_is_refused() {
        let never = AskEvery::read("while_waiting = 5\nafter_found = 0").unwrap();
        assert_eq!(never.after_found(), None);
        assert_eq!(
            AskEvery::read("while_waiting = 0\nafter_found = 1"),
            Err(AskEveryProblem::NoPause)
        );
    }

    #[test]
    fn anything_else_is_refused_and_never_defaulted() {
        for text in [
            "",
            "while_waiting = 2",
            "after_found = 60",
            "while_waiting = -1\nafter_found = 1",
            "while_waiting = \"2\"\nafter_found = 1",
            "while_waiting = 2.5\nafter_found = 1",
        ] {
            assert!(AskEvery::read(text).is_err(), "{text:?}");
        }
        assert!(matches!(
            AskEvery::read("= ="),
            Err(AskEveryProblem::NotToml(_))
        ));
    }
}
