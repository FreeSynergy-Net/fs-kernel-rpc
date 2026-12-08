//! Where the name of a new run comes from.
//!
//! Pattern: Strategy (the source of ids is a port of the door, [`Ports::run_ids`](super::Ports)); no counter and no process id
//! is shared between doors.

/// Pattern: Strategy - gives every new run its name.
///
/// A source never gives the same name twice, also not after a restart of the program: a condition may remember what a run did
/// under that name. The name grants nothing (no door takes it from a caller); it only says which run is meant.
pub trait RunIds {
    /// The name of the next run.
    fn next_id(&self) -> String;
}

impl<F: Fn() -> String> RunIds for F {
    fn next_id(&self) -> String {
        self()
    }
}

/// Pattern: Strategy - the default: `urn:fs:run:` and a random UUID (version 4, 122 bits from the random source of the system).
#[derive(Clone, Copy, Debug, Default)]
pub struct RandomRunIds;

impl RunIds for RandomRunIds {
    fn next_id(&self) -> String {
        format!("urn:fs:run:{}", uuid::Uuid::new_v4())
    }
}
