//! The floor of the hang times: what a policy that comes as DATA (the starter's file) may never go below.
//!
//! Pattern: Smart Constructor (parse, don't validate) over [`HangTimes`]. Why a floor: a hang verdict lets a takeover END a
//! running server, so a data value that makes the verdict quick would let a bad policy kill healthy programs. Data may only
//! RAISE the limits above the floor (the defaults are the floor); a value below it is REFUSED, never clamped silently. Code
//! that builds `HangTimes` by hand (tests, a program's own constants) is not data and is not checked here.

use std::time::Duration;

use super::HangTimes;

/// The lowest `no_beat` a data policy may set (the plan's default).
pub const FLOOR_NO_BEAT: Duration = Duration::from_secs(10);
/// The lowest `no_progress` a data policy may set.
pub const FLOOR_NO_PROGRESS: Duration = Duration::from_secs(90);
/// The lowest `no_tick` a data policy may set.
pub const FLOOR_NO_TICK: Duration = Duration::from_secs(10);
/// The lowest `ping` interval (asking more often than this is a load, not a policy).
pub const FLOOR_PING: Duration = Duration::from_millis(500);

/// Which limit of a data policy was below its floor, or inconsistent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolicyRefused {
    /// `ping` is below [`FLOOR_PING`].
    Ping,
    /// `no_beat` is below [`FLOOR_NO_BEAT`].
    NoBeat,
    /// `no_progress` is below [`FLOOR_NO_PROGRESS`].
    NoProgress,
    /// `no_tick` is below [`FLOOR_NO_TICK`].
    NoTick,
    /// `ping` is not shorter than `no_beat`: a program could never be asked twice before it counts as hanging.
    PingNotBelowNoBeat,
}

impl HangTimes {
    /// The limits of a policy that comes as data: refused when any value is below its floor.
    ///
    /// # Errors
    /// The first limit below its floor (in the order `ping`, `no_beat`, `no_progress`, `no_tick`), or `ping` not below `no_beat`.
    pub fn from_data(
        ping: Duration,
        no_beat: Duration,
        no_progress: Duration,
        no_tick: Duration,
    ) -> Result<Self, PolicyRefused> {
        if ping < FLOOR_PING {
            return Err(PolicyRefused::Ping);
        }
        if no_beat < FLOOR_NO_BEAT {
            return Err(PolicyRefused::NoBeat);
        }
        if no_progress < FLOOR_NO_PROGRESS {
            return Err(PolicyRefused::NoProgress);
        }
        if no_tick < FLOOR_NO_TICK {
            return Err(PolicyRefused::NoTick);
        }
        if ping >= no_beat {
            return Err(PolicyRefused::PingNotBelowNoBeat);
        }
        Ok(Self {
            ping,
            no_beat,
            no_progress,
            no_tick,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn s(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn the_defaults_are_exactly_on_the_floor_and_pass() {
        let d = HangTimes::default();
        let got = HangTimes::from_data(d.ping, d.no_beat, d.no_progress, d.no_tick).expect("floor");
        assert_eq!(
            (got.ping, got.no_beat, got.no_progress, got.no_tick),
            (d.ping, d.no_beat, d.no_progress, d.no_tick)
        );
    }

    #[test]
    fn data_may_raise_every_limit() {
        let got = HangTimes::from_data(s(5), s(60), s(600), s(30)).expect("raised");
        assert_eq!((got.no_beat, got.no_progress), (s(60), s(600)));
    }

    #[test]
    fn a_value_below_its_floor_is_refused_not_clamped() {
        let ok = (s(2), s(10), s(90), s(10));
        assert_eq!(
            HangTimes::from_data(Duration::from_millis(499), ok.1, ok.2, ok.3).unwrap_err(),
            PolicyRefused::Ping
        );
        assert_eq!(
            HangTimes::from_data(ok.0, s(9), ok.2, ok.3).unwrap_err(),
            PolicyRefused::NoBeat
        );
        assert_eq!(
            HangTimes::from_data(ok.0, ok.1, s(89), ok.3).unwrap_err(),
            PolicyRefused::NoProgress
        );
        assert_eq!(
            HangTimes::from_data(ok.0, ok.1, ok.2, s(9)).unwrap_err(),
            PolicyRefused::NoTick
        );
    }

    #[test]
    fn ping_must_be_shorter_than_no_beat() {
        assert_eq!(
            HangTimes::from_data(s(10), s(10), s(90), s(10)).unwrap_err(),
            PolicyRefused::PingNotBelowNoBeat
        );
    }

    #[test]
    fn the_ping_floor_itself_passes() {
        assert!(HangTimes::from_data(FLOOR_PING, s(10), s(90), s(10)).is_ok());
    }

    #[test]
    fn a_zero_policy_is_refused() {
        assert!(
            HangTimes::from_data(
                Duration::ZERO,
                Duration::ZERO,
                Duration::ZERO,
                Duration::ZERO
            )
            .is_err()
        );
    }
}
