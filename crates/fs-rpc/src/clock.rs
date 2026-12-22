//! "Now", as something a door is handed.
//!
//! Pattern: Strategy (the clock is the shared `fs_kernel_types::Clock` the owner of the door chooses, [`Ports::clock`](crate::Ports)); the door
//! only asks what it was handed. [`system_clock`] is the one place that makes the clock of the system.

use std::sync::Arc;

use fs_kernel_types::{Clock, SystemClock};

/// The wall clock of the system.
pub(crate) fn system_clock() -> Arc<dyn Clock> {
    Arc::new(SystemClock)
}
