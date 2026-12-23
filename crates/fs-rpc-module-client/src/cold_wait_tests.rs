//! Tests of the cold-start wait ([`super`]): a fake stopwatch only counts, nothing sleeps.
//!
//! Pattern: Fake (Test Double) - the `Stopwatch` port with a counter instead of time.

use std::cell::Cell;

use super::*;
use super::{Stopwatch, Waiting};

/// A clock that only counts: `pause` moves the time, nothing sleeps.
#[derive(Default)]
struct Fake(Cell<Duration>);

impl Stopwatch for Fake {
    fn elapsed(&self) -> Duration {
        self.0.get()
    }
    fn pause(&self, pause: Duration) {
        self.0.set(self.0.get() + pause);
    }
}

fn data(answer_secs: u64) -> ColdStart {
    ColdStart {
        answer: Duration::from_secs(answer_secs),
        ..ColdStart::shipped()
    }
}

#[test]
fn the_shipped_data_reads_and_names_the_old_defaults() {
    let s = ColdStart::shipped();
    assert_eq!(s, ColdStart::last_resort());
    assert!(s.listen >= Duration::from_secs(30));
}

#[test]
fn a_row_that_does_not_read_keeps_the_base() {
    let base = ColdStart::last_resort();
    let got = ColdStart::parse("listen_secs = \"soon\"\nanswer_secs = 7\n", base);
    assert_eq!(got.listen, base.listen);
    assert_eq!(got.answer, Duration::from_secs(7));
    assert_eq!(ColdStart::parse("not toml {{", base), base);
}

#[test]
fn a_service_that_is_ready_at_once_is_not_waited_for() {
    let clock = Fake::default();
    let wait = Growing::of(&data(5), &clock);
    assert!(wait.until(&mut || true));
    assert_eq!(clock.elapsed(), Duration::ZERO);
}

#[test]
fn it_waits_with_growing_pauses_until_ready() {
    let clock = Fake::default();
    let wait = Growing::of(&data(60), &clock);
    let mut asked = 0;
    assert!(wait.until(&mut || {
        asked += 1;
        asked == 4
    }));
    // 100 + 200 + 400 ms between the four questions
    assert_eq!(clock.elapsed(), Duration::from_millis(700));
}

#[test]
fn it_gives_up_at_the_bound_and_never_waits_longer() {
    let clock = Fake::default();
    let wait = Growing::of(&data(3), &clock);
    assert!(!wait.until(&mut || false));
    assert_eq!(clock.elapsed(), Duration::from_secs(3));
}
