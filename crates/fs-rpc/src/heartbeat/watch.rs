//! When is a program hanging? A pure rule over what the pings said, with made-up times.
//!
//! Pattern: State machine over time (the clock is an argument, so every case is a test without waiting). Hanging means: no heartbeat
//! for `no_beat`, or no progress for `no_progress` (a busy program whose number stands still; a program that beats but does
//! not answer its contract for that long). A program that is busy and moving is never hanging.

use std::time::{Duration, Instant};

use super::{Beat, Pulse};

/// The limits of the hang rule. The fields are PRIVATE: a policy that comes as data is built only by [`HangTimes::from_data`]
/// (which refuses a value below its floor), a program's own constants by [`HangTimes::at_least_floor`] (a `const fn` that
/// fails to compile below the floor), and the defaults are the plan. Tests build unchecked values with the `fake` feature.
///
/// A struct literal does not compile, so the floor cannot be skipped:
///
/// ```compile_fail
/// use std::time::Duration;
/// let _ = fs_rpc::HangTimes {
///     ping: Duration::ZERO,
///     no_beat: Duration::ZERO,
///     no_progress: Duration::ZERO,
///     no_tick: Duration::ZERO,
/// };
/// ```
#[derive(Clone, Copy, Debug)]
pub struct HangTimes {
    ping: Duration,
    no_beat: Duration,
    no_progress: Duration,
    no_tick: Duration,
}

impl HangTimes {
    /// The values as they are, no floor (the callers check or are constants).
    pub(super) const fn raw(
        ping: Duration,
        no_beat: Duration,
        no_progress: Duration,
        no_tick: Duration,
    ) -> Self {
        Self {
            ping,
            no_beat,
            no_progress,
            no_tick,
        }
    }

    /// How often to ask.
    #[must_use]
    pub const fn ping(&self) -> Duration {
        self.ping
    }

    /// Hanging after this long without any answer.
    #[must_use]
    pub const fn no_beat(&self) -> Duration {
        self.no_beat
    }

    /// Hanging after this long without progress (`Busy` with a number that stands still, or `Alive` while the contract is
    /// silent). 90 s: a program may stand still for a load of 60 s during a self-update.
    #[must_use]
    pub const fn no_progress(&self) -> Duration {
        self.no_progress
    }

    /// Hanging when the work thread's tick is older than this while the program does not say `Busy` (the heartbeat thread
    /// answers, the work thread is blocked).
    #[must_use]
    pub const fn no_tick(&self) -> Duration {
        self.no_tick
    }

    /// Unchecked values for tests (feature `fake`, never in a release tree).
    #[cfg(any(test, feature = "fake"))]
    #[must_use]
    pub const fn made_up(
        ping: Duration,
        no_beat: Duration,
        no_progress: Duration,
        no_tick: Duration,
    ) -> Self {
        Self::raw(ping, no_beat, no_progress, no_tick)
    }

    /// This value with another `no_beat`, unchecked (tests).
    #[cfg(any(test, feature = "fake"))]
    #[must_use]
    pub const fn with_no_beat(mut self, value: Duration) -> Self {
        self.no_beat = value;
        self
    }

    /// This value with another `no_progress`, unchecked (tests).
    #[cfg(any(test, feature = "fake"))]
    #[must_use]
    pub const fn with_no_progress(mut self, value: Duration) -> Self {
        self.no_progress = value;
        self
    }

    /// This value with another `no_tick`, unchecked (tests).
    #[cfg(any(test, feature = "fake"))]
    #[must_use]
    pub const fn with_no_tick(mut self, value: Duration) -> Self {
        self.no_tick = value;
        self
    }
}

impl Default for HangTimes {
    fn default() -> Self {
        Self::raw(
            Duration::from_secs(2),
            Duration::from_secs(10),
            Duration::from_secs(90),
            Duration::from_secs(10),
        )
    }
}

/// Why a program counts as hanging.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hung {
    /// No heartbeat in `no_beat`.
    NoBeat,
    /// No progress in `no_progress`.
    NoProgress,
    /// The heartbeat answers but the work thread's tick stands still for `no_tick`, and the program does not say busy.
    NoTick,
}

/// What the pings say so far.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// No answer yet, but not long enough to say anything.
    Waiting,
    /// It beats, and is not busy.
    Alive,
    /// It is busy and moving: never to be ended; the person is told what it does.
    Busy {
        /// What it does (text key).
        what: String,
        /// The last progress number.
        progress: u64,
    },
    /// It hangs.
    Hung(Hung),
}

/// The record of the pings of one silent program.
#[derive(Debug)]
pub struct Watch {
    times: HangTimes,
    began: Instant,
    last_beat: Instant,
    progress: Option<(u64, Instant)>,
}

impl Watch {
    /// A record that starts at `now`, when the program was first found silent.
    #[must_use]
    pub fn new(times: HangTimes, now: Instant) -> Self {
        Self {
            times,
            began: now,
            last_beat: now,
            progress: None,
        }
    }

    /// Take one ping: `pulse` is the answer, or `None` if there was none in time.
    pub fn observe(&mut self, now: Instant, pulse: Option<&Pulse>) -> Verdict {
        let since = |t: Instant| now.saturating_duration_since(t);
        match pulse.map(|p| (&p.beat, p.tick_age)) {
            None => {
                if since(self.last_beat) >= self.times.no_beat() {
                    Verdict::Hung(Hung::NoBeat)
                } else {
                    Verdict::Waiting
                }
            }
            Some((Beat::Alive, tick_age)) => {
                self.last_beat = now;
                self.progress = None;
                // The tick must have stood still for the whole watch: the watch itself lasted `no_tick` and the last tick is older than that.
                // So the contract falling silent for 2 s never ends anything, however old the program is.
                if since(self.began) >= self.times.no_tick()
                    && tick_age.is_some_and(|age| age >= self.times.no_tick())
                {
                    Verdict::Hung(Hung::NoTick)
                } else if since(self.began) >= self.times.no_progress() {
                    Verdict::Hung(Hung::NoProgress)
                } else {
                    Verdict::Alive
                }
            }
            Some((Beat::Busy { what, progress }, _)) => {
                self.last_beat = now;
                let moved_at = match self.progress {
                    Some((p, at)) if p == *progress => at,
                    _ => now,
                };
                self.progress = Some((*progress, moved_at));
                if since(moved_at) >= self.times.no_progress() {
                    Verdict::Hung(Hung::NoProgress)
                } else {
                    Verdict::Busy {
                        what: what.clone(),
                        progress: *progress,
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "watch_tests.rs"]
mod tests;
