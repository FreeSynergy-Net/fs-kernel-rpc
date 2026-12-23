//! How the host waits for a module that said "not set up yet": the first pause, the longest pause and the deadline after which it stops
//! asking. Named DATA with shipped defaults (the same style as [`super::answer::Limits`]); nothing of it stands in the code that waits.
//!
//! Pattern: Value Object (named data, a changeable default) + Strategy by data (the backoff steps are made from it).

use std::time::Duration;

/// The patience of the host with a module that waits for its owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Patience {
    /// The pause before the first new question; every next pause is twice as long.
    pub first: Duration,
    /// The longest pause between two questions (the module asks its owner source every 2 s while it waits).
    pub longest: Duration,
    /// After this long the host stops asking and says `source-still-waiting` once; the window is never held back by it.
    pub deadline: Duration,
}

impl Default for Patience {
    fn default() -> Self {
        Self {
            first: Duration::from_millis(100),
            longest: Duration::from_secs(2),
            deadline: Duration::from_secs(60),
        }
    }
}

impl Patience {
    /// The pauses in order: `first`, then doubled up to `longest` (the last one repeats; `fs_rpc::Backoff` keeps the order).
    #[must_use]
    pub fn steps(&self) -> Vec<Duration> {
        let longest = self.longest.max(Duration::from_millis(1));
        let mut step = self.first.clamp(Duration::from_millis(1), longest);
        let mut out = vec![step];
        while step < longest {
            step = (step * 2).min(longest);
            out.push(step);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_pauses_double_from_the_first_to_the_longest() {
        let ms: Vec<u128> = Patience::default()
            .steps()
            .iter()
            .map(Duration::as_millis)
            .collect();
        assert_eq!(ms, [100, 200, 400, 800, 1600, 2000]);
    }

    #[test]
    fn a_zero_first_pause_or_a_longest_below_it_never_loops_for_ever() {
        let p = Patience {
            first: Duration::ZERO,
            longest: Duration::ZERO,
            deadline: Duration::from_secs(1),
        };
        assert_eq!(p.steps(), [Duration::from_millis(1)]);
        let p = Patience {
            first: Duration::from_secs(5),
            longest: Duration::from_secs(1),
            ..p
        };
        assert_eq!(p.steps(), [Duration::from_secs(1)]);
    }
}
