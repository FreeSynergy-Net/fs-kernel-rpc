//! The `run` of the step key of a held window: unique for every session of every process, so a new process (or window) never
//! repeats the `(run, step)` of an earlier one. The module treats an equal `(run, step)` as the repeat of ONE call and acts once;
//! a run that was only the instance (`tasks#1`) and a step that counted from 1 in every process made the first write after a
//! restart look like a repeat of the first write before it (silently not done, or refused with a wrong error).
//!
//! Pattern: Value Object (the key is its parts, equal parts equal key) made by a Factory (`RunKey::new`); no new dependency: the
//! process id, the start time of the process (taken once) and a counter of the sessions of this process.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// The sessions made in this process so far (two windows with the same instance name never share a run).
static SERIAL: AtomicU64 = AtomicU64::new(0);

/// The start of this process in nanoseconds since the epoch, taken at the first call (the process id can be reused, this is not).
fn started() -> u128 {
    static START: OnceLock<u128> = OnceLock::new();
    *START.get_or_init(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    })
}

/// The run of one session: `<instance>/<pid>.<start>.<serial>`; the instance stays readable in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunKey(String);

impl RunKey {
    /// A key no earlier session of this or of any other process has had.
    pub fn new(instance: &str) -> Self {
        let serial = SERIAL.fetch_add(1, Ordering::SeqCst);
        Self::from_parts(instance, std::process::id(), started(), serial)
    }

    /// The key of given parts (what two processes would each bring).
    fn from_parts(instance: &str, process: u32, started: u128, serial: u64) -> Self {
        Self(format!("{instance}/{process}.{started:x}.{serial}"))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::RunKey;

    #[test]
    fn the_parts_make_the_key_and_the_instance_stays_readable() {
        let k = RunKey::from_parts("tasks#1", 42, 255, 0);
        assert_eq!(k.as_str(), "tasks#1/42.ff.0");
    }

    #[test]
    fn a_reused_process_id_or_a_second_window_still_makes_another_key() {
        let a = RunKey::from_parts("tasks#1", 42, 1, 0);
        assert_ne!(
            a,
            RunKey::from_parts("tasks#1", 42, 2, 0),
            "same pid, later start"
        );
        assert_ne!(
            a,
            RunKey::from_parts("tasks#1", 42, 1, 1),
            "same process, second session"
        );
        assert_ne!(RunKey::new("tasks#1"), RunKey::new("tasks#1"));
    }
}
