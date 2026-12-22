//! What the repository asks of its surroundings. Pattern: Strategy (clock and log are replaceable; the tests never sleep).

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
