//! "Now", as something a door is handed.
//!
//! Pattern: Strategy (the clock is a closure the owner of the door chooses, [`Ports::clock`](crate::Ports)); the door only
//! asks what it was handed. [`system_clock`] is the one place that reads the wall clock of the system.

use std::rc::Rc;

use fs_types::Utc;

/// Pattern: Strategy - the "now" of `Ask.at` at a living call. Never a value from a caller.
pub type Clock = Rc<dyn Fn() -> Utc>;

/// The wall clock of the system.
pub(crate) fn system_clock() -> Clock {
    Rc::new(|| Utc::from_millis(chrono::Utc::now().timestamp_millis()))
}
