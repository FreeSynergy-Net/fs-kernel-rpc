//! The "me" a service serves for, and the one line it says when the owner source later answers something else.
//!
//! Pattern: Value Object with a one-shot Observer - a found "me" is kept for the life of the process (one store, one owner); it is
//! never replaced. It says ONCE when the source now answers something else.

use std::fmt;

use fs_kernel_interfaces::owner::OwnerProblem;
use fs_kernel_types::{BasicValue, PersonRef};

/// Whether the one line was said (a two-value object, not a `bool`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Drifted {
    Not,
    Told,
}

/// Pattern: Value Object - the "me" this service serves for.
pub(crate) struct KeptMe {
    me: PersonRef,
    drifted: Drifted,
}

/// Pattern: Value Object - the one log line: code `owner-changed`, what the source said, the kept me, and what to do.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Drift {
    said: String,
    kept: String,
}

impl fmt::Display for Drift {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "owner-changed: the owner source now answers {}; this service keeps {} until it is restarted",
            self.said, self.kept
        )
    }
}

impl KeptMe {
    pub(crate) fn new(me: PersonRef) -> Self {
        Self {
            me,
            drifted: Drifted::Not,
        }
    }

    /// `Some(line)` the FIRST time `answer` is `NoMe` or another "me"; `None` for the same "me", for `Unreachable` and `Invalid`
    /// (not a change of "me"), and for every answer after the first drift.
    pub(crate) fn heard(&mut self, answer: &Result<PersonRef, OwnerProblem>) -> Option<Drift> {
        if self.drifted == Drifted::Told {
            return None;
        }
        let said = match answer {
            Ok(me) if *me == self.me => return None,
            Ok(other) => format!("another person ({})", other.id.canonical()),
            Err(OwnerProblem::NoMe { .. }) => "no \"me\"".to_owned(),
            Err(_) => return None,
        };
        self.drifted = Drifted::Told;
        Some(Drift {
            said,
            kept: self.me.id.canonical(),
        })
    }

    /// Whether the one line was said: asking more is pointless then.
    pub(crate) fn has_drifted(&self) -> bool {
        self.drifted == Drifted::Told
    }
}

#[cfg(test)]
mod tests {
    use fs_kernel_interfaces::owner::OwnerProblem;
    use fs_kernel_interfaces::owner::fake::person;

    use super::KeptMe;

    const A: &str = "urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e01";
    const B: &str = "urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e02";

    #[test]
    fn it_says_the_first_drift_once() {
        let mut kept = KeptMe::new(person(A));
        let down = Err(OwnerProblem::Unreachable { reason: "x".into() });
        assert!(kept.heard(&Ok(person(A))).is_none());
        assert!(
            kept.heard(&down).is_none(),
            "unreachable is not a change of me"
        );
        let line = kept
            .heard(&Err(OwnerProblem::NoMe { hint: "h".into() }))
            .unwrap();
        assert!(line.to_string().starts_with("owner-changed:"), "{line}");
        assert!(kept.has_drifted());
        assert!(kept.heard(&Ok(person(B))).is_none(), "said once");
    }

    #[test]
    fn another_person_is_a_drift() {
        let mut kept = KeptMe::new(person(A));
        assert!(kept.heard(&Ok(person(B))).is_some());
    }
}
