//! What the repository asks of its surroundings. Pattern: Strategy (clock and log are replaceable; the tests never sleep).

use std::time::Instant;

/// Pattern: Strategy – the time the re-read limit is measured with.
pub trait Clock: Send + Sync {
    /// Now, never going back.
    fn now(&self) -> Instant;
}

/// The clock of the system.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }
}

/// Pattern: Strategy – where the reasons of a reading go.
pub trait Journal: Send + Sync {
    /// One line.
    fn note(&self, line: &str);
}

/// The standard error stream of the process.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stderr;

impl Journal for Stderr {
    fn note(&self, line: &str) {
        eprintln!("fs-kernel-providers: {line}");
    }
}
