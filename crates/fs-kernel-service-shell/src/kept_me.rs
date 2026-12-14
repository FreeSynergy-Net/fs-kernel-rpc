//! The "me" a service serves for, and the one line it writes when the owner source says something else later.
//!
//! Pattern: Value Object with a one-shot Observer - a found "me" is kept for the life of the process (one store, one owner); it
//! says ONCE when the source now answers another one, and then is quiet.

use std::fmt;

use fs_interfaces::owner::OwnerProblem;
use fs_types::{BasicValue, PersonRef};

/// Whether the drift was told already. Two words, not a bare `bool`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Drifted {
    Not,
    Told,
}

/// Pattern: Value Object - the one log line: code `owner-changed`, what the source said, the kept me.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Drift {
    answer: String,
    kept: String,
}

impl fmt::Display for Drift {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "owner-changed: the owner source now answers {}; this service keeps {} until it is restarted (restart this service to follow it)",
            self.answer, self.kept
        )
    }
}

/// Pattern: Value Object with a one-shot Observer - the "me" this service serves for.
pub(crate) struct KeptMe {
    me: PersonRef,
    drifted: Drifted,
}

impl KeptMe {
    pub(crate) fn new(me: PersonRef) -> Self {
        Self {
            me,
            drifted: Drifted::Not,
        }
    }

    /// `Some(line)` the FIRST time `answer` is `Err(NoMe)` or `Ok(other)`; `None` for the same "me", for `Unreachable` and
    /// `Invalid` (not a change of "me": the source is down or garbled, nothing was said about "me"), and for every answer
    /// after the first drift.
    pub(crate) fn heard(&mut self, answer: &Result<PersonRef, OwnerProblem>) -> Option<Drift> {
        if self.drifted == Drifted::Told {
            return None;
        }
        let said = match answer {
            Ok(other) if *other == self.me => return None,
            Ok(other) => other.id.canonical(),
            Err(problem @ OwnerProblem::NoMe { .. }) => problem.code().to_owned(),
            Err(_) => return None,
        };
        self.drifted = Drifted::Told;
        Some(Drift {
            answer: said,
            kept: self.me.id.canonical(),
        })
    }
}

#[cfg(test)]
mod tests {
    use fs_interfaces::owner::OwnerProblem;
    use fs_interfaces::owner::fake::person;

    use super::KeptMe;

    const ME: &str = "urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e01";
    const OTHER: &str = "urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e02";

    fn no_me() -> OwnerProblem {
        OwnerProblem::NoMe { hint: "x".into() }
    }

    #[test]
    fn the_same_me_and_a_source_that_is_down_say_nothing() {
        let mut kept = KeptMe::new(person(ME));
        assert!(kept.heard(&Ok(person(ME))).is_none());
        let down = OwnerProblem::Unreachable { reason: "x".into() };
        assert!(kept.heard(&Err(down)).is_none());
        let garbled = OwnerProblem::Invalid { reason: "x".into() };
        assert!(kept.heard(&Err(garbled)).is_none());
        // Nothing of that told a drift, so a real one is still told.
        assert!(kept.heard(&Err(no_me())).is_some());
    }

    #[test]
    fn the_first_drift_is_told_once_whatever_comes_after() {
        for first in [Err(no_me()), Ok(person(OTHER))] {
            let mut kept = KeptMe::new(person(ME));
            let line = kept
                .heard(&first)
                .expect("the first drift is told")
                .to_string();
            assert!(
                line.contains("owner-changed") && line.contains("restart"),
                "{line}"
            );
            assert!(line.contains(ME), "it names the kept me: {line}");
            for later in [Err(no_me()), Ok(person(OTHER)), Ok(person(ME))] {
                assert!(kept.heard(&later).is_none());
            }
        }
    }
}
