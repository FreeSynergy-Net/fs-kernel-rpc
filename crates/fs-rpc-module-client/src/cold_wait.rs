//! The wait of a COLD first start: a module service that was just started listens, but answers its first question (`hello`) only after
//! it made its database and folders. The window waits for it, asking again with growing pauses until the bound; it never opens blank
//! on the first try. The bound and the pauses are named DATA (`data/cold-start.toml`), read once into [`ColdStart`]; the clock is a
//! trait, so a test uses a fake and never sleeps.
//!
//! Pattern: Strategy (`Waiting`: the way a window waits for a thing to be ready) over Value Object (`ColdStart`, data) with the clock
//! as a Port (`Stopwatch`); Tell, don't ask: the caller hands the probe over and gets "ready" or "gave up".

use std::time::Duration;

use super::patience::Patience;

const DATA: &str = include_str!("../data/cold-start.toml");

/// The seconds of the shipped data and the pauses of the asking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColdStart {
    /// How long a service that is started now gets to listen.
    pub listen: Duration,
    /// How long a service that listens gets to answer its first question.
    pub answer: Duration,
    /// The first pause (doubles up to `pause_max`).
    pub pause_first: Duration,
    /// The longest pause.
    pub pause_max: Duration,
}

impl ColdStart {
    /// The rows of `text`; a row that is missing or does not read keeps the value of `base`.
    fn parse(text: &str, base: Self) -> Self {
        let doc = text.parse::<toml::Table>().unwrap_or_default();
        let number = |key: &str| {
            doc.get(key)
                .and_then(toml::Value::as_integer)
                .and_then(|n| u64::try_from(n).ok())
        };
        let secs = |key: &str, keep: Duration| number(key).map_or(keep, Duration::from_secs);
        let millis = |key: &str, keep: Duration| number(key).map_or(keep, Duration::from_millis);
        Self {
            listen: secs("listen_secs", base.listen),
            answer: secs("answer_secs", base.answer),
            pause_first: millis("pause_first_ms", base.pause_first),
            pause_max: millis("pause_max_ms", base.pause_max),
        }
    }

    /// The shipped data. Only if the shipped file itself cannot be read (a test proves it can) these last-resort values stand.
    #[must_use]
    pub fn shipped() -> Self {
        Self::parse(DATA, Self::last_resort())
    }

    fn last_resort() -> Self {
        Self {
            listen: Duration::from_secs(30),
            answer: Duration::from_secs(30),
            pause_first: Duration::from_millis(100),
            pause_max: Duration::from_secs(2),
        }
    }

    /// The pauses in order: `pause_first`, doubled up to `pause_max`, the last one repeats.
    fn pauses(&self) -> Patience {
        let one_ms = Duration::from_millis(1);
        let longest = self.pause_max.max(one_ms);
        Patience {
            first: self.pause_first.clamp(one_ms, longest),
            longest,
            deadline: self.answer,
        }
    }
}

/// Time as the wait sees it: the only two things it needs.
pub trait Stopwatch {
    /// How long the wait has gone on.
    fn elapsed(&self) -> Duration;
    /// Let `pause` pass.
    fn pause(&self, pause: Duration);
}

impl<T: Stopwatch + ?Sized> Stopwatch for &T {
    fn elapsed(&self) -> Duration {
        (**self).elapsed()
    }
    fn pause(&self, pause: Duration) {
        (**self).pause(pause);
    }
}

/// The real stopwatch: sleeps.
#[derive(Debug)]
pub struct RealStopwatch(std::time::Instant);

impl Default for RealStopwatch {
    fn default() -> Self {
        Self(std::time::Instant::now())
    }
}

impl Stopwatch for RealStopwatch {
    fn elapsed(&self) -> Duration {
        self.0.elapsed()
    }
    fn pause(&self, pause: Duration) {
        std::thread::sleep(pause);
    }
}

/// Pattern: Strategy - how a window waits until a thing is ready.
pub trait Waiting {
    /// Ask `ready` until it says yes (`true`) or the wait gives up (`false`). `ready` is asked at least once.
    fn until(&self, ready: &mut dyn FnMut() -> bool) -> bool;
}

/// Waits with growing pauses until the bound of the data.
pub struct Growing<C: Stopwatch> {
    pauses: Vec<Duration>,
    bound: Duration,
    watch: C,
}

impl<C: Stopwatch> Growing<C> {
    /// A wait over the data `start` and the stopwatch `watch`.
    pub fn of(start: &ColdStart, watch: C) -> Self {
        let patience = start.pauses();
        Self {
            pauses: patience.steps(),
            bound: patience.deadline,
            watch,
        }
    }
}

impl<C: Stopwatch> Waiting for Growing<C> {
    fn until(&self, ready: &mut dyn FnMut() -> bool) -> bool {
        let last = self
            .pauses
            .last()
            .copied()
            .unwrap_or(Duration::from_millis(1));
        let mut pauses = self.pauses.iter().copied().chain(std::iter::repeat(last));
        loop {
            if ready() {
                return true;
            }
            let left = self.bound.saturating_sub(self.watch.elapsed());
            if left.is_zero() {
                return false;
            }
            let pause = pauses.next().unwrap_or(left);
            self.watch.pause(pause.min(left));
        }
    }
}

#[cfg(test)]
#[path = "cold_wait_tests.rs"]
mod tests;
