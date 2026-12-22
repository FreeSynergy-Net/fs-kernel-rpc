//! Test clocks for the door: a clock the test moves by hand and a clock that ticks at every read.
//!
//! Pattern: Test double (Fake) over `fs_kernel_types::Clock` (the door holds `Arc<dyn Clock>`, so the doubles are `Send + Sync`: an atomic, no `Cell`).

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use fs_kernel_types::{Clock, Utc};

/// A clock that says the milliseconds a test last set.
#[derive(Clone, Default)]
pub struct StepClock(Arc<AtomicI64>);

impl StepClock {
    /// A clock stopped at `millis`.
    pub fn at(millis: i64) -> Self {
        Self(Arc::new(AtomicI64::new(millis)))
    }

    /// Moves the clock to `millis`.
    pub fn set(&self, millis: i64) {
        self.0.store(millis, Ordering::SeqCst);
    }

    /// The milliseconds now.
    pub fn get(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }

    /// The clock as the door takes it.
    pub fn shared(&self) -> Arc<dyn Clock> {
        Arc::new(self.clone())
    }
}

impl Clock for StepClock {
    fn now(&self) -> Utc {
        Utc::from_millis(self.get())
    }
}

/// A clock that counts one millisecond up at every read: two reads of "now" give two values.
#[derive(Default)]
pub struct TickClock(AtomicI64);

impl Clock for TickClock {
    fn now(&self) -> Utc {
        Utc::from_millis(self.0.fetch_add(1, Ordering::SeqCst) + 1)
    }
}
