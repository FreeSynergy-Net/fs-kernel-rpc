//! The floor of the hang times: what a policy that comes as DATA may never go below.
//!
//! Pattern: Smart Constructor (parse, don't validate) over [`HangTimes`]. Why a floor: a hang verdict lets a takeover END a
//! running server, so a data value that makes the verdict quick would let a bad policy kill healthy programs. Data may only
//! RAISE `no_beat`, `no_progress` and `no_tick` above the plan's defaults (they are the floor); `ping` may go down to the beat
//! cadence of the program (it beats every [`FLOOR_PING`], asking faster brings no new fact). A value below its floor is
//! REFUSED, never clamped silently. `HangTimes` has no public fields, so this constructor (or [`HangTimes::at_least_floor`] for
//! a program's own constants) is the only way in outside tests.

use std::time::Duration;

use super::HangTimes;
use super::beating::EVERY;

/// The lowest `ping` interval: the one beat cadence of [`Beating`](super::Beating), shared.
pub const FLOOR_PING: Duration = EVERY;
/// The lowest `no_beat` a data policy may set (the plan's default).
pub const FLOOR_NO_BEAT: Duration = Duration::from_secs(10);
/// The lowest `no_progress` a data policy may set.
pub const FLOOR_NO_PROGRESS: Duration = Duration::from_secs(90);
/// The lowest `no_tick` a data policy may set.
pub const FLOOR_NO_TICK: Duration = Duration::from_secs(10);
/// `no_beat` must hold at least this many pings: one slow answer alone must never make a hang verdict that can end a server.
pub const PINGS_PER_NO_BEAT: u32 = 3;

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
    /// `no_beat` is below [`PINGS_PER_NO_BEAT`] times `ping`.
    NoBeatBelowThreePings,
}

/// The first refusal, in the order ping, floors of the three limits, then the ratio; `None` = the policy holds the floor.
const fn refusal(
    ping: Duration,
    no_beat: Duration,
    no_progress: Duration,
    no_tick: Duration,
) -> Option<PolicyRefused> {
    if ping.as_nanos() < FLOOR_PING.as_nanos() {
        Some(PolicyRefused::Ping)
    } else if no_beat.as_nanos() < FLOOR_NO_BEAT.as_nanos() {
        Some(PolicyRefused::NoBeat)
    } else if no_progress.as_nanos() < FLOOR_NO_PROGRESS.as_nanos() {
        Some(PolicyRefused::NoProgress)
    } else if no_tick.as_nanos() < FLOOR_NO_TICK.as_nanos() {
        Some(PolicyRefused::NoTick)
    } else if no_beat.as_nanos() < ping.as_nanos() * PINGS_PER_NO_BEAT as u128 {
        Some(PolicyRefused::NoBeatBelowThreePings)
    } else {
        None
    }
}

impl HangTimes {
    /// The limits of a policy that comes as data: refused when any value is below its floor.
    ///
    /// # Errors
    /// The first limit below its floor (in the order `ping`, `no_beat`, `no_progress`, `no_tick`), or `no_beat` below three
    /// pings.
    pub fn from_data(
        ping: Duration,
        no_beat: Duration,
        no_progress: Duration,
        no_tick: Duration,
    ) -> Result<Self, PolicyRefused> {
        match refusal(ping, no_beat, no_progress, no_tick) {
            Some(why) => Err(why),
            None => Ok(Self::raw(ping, no_beat, no_progress, no_tick)),
        }
    }

    /// A program's own constant limits. In a `const` this does not COMPILE below the floor.
    ///
    /// # Panics
    /// A value is below its floor (in a `const` item: a compile error).
    #[must_use]
    pub const fn at_least_floor(
        ping: Duration,
        no_beat: Duration,
        no_progress: Duration,
        no_tick: Duration,
    ) -> Self {
        assert!(
            refusal(ping, no_beat, no_progress, no_tick).is_none(),
            "hang times below the floor"
        );
        Self::raw(ping, no_beat, no_progress, no_tick)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn s(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn the_defaults_pass_the_floor() {
        let d = HangTimes::default();
        let got = HangTimes::from_data(d.ping(), d.no_beat(), d.no_progress(), d.no_tick());
        assert!(got.is_ok(), "{got:?}");
    }

    #[test]
    fn data_may_raise_every_limit() {
        let got = HangTimes::from_data(s(5), s(60), s(600), s(30)).expect("raised");
        assert_eq!((got.no_beat(), got.no_progress()), (s(60), s(600)));
    }

    #[test]
    fn a_value_below_its_floor_is_refused_not_clamped() {
        let (p, b, g, t) = (s(2), s(10), s(90), s(10));
        let below_ping = FLOOR_PING
            .checked_sub(Duration::from_millis(1))
            .expect("floor is above 1 ms");
        assert_eq!(
            HangTimes::from_data(below_ping, b, g, t).unwrap_err(),
            PolicyRefused::Ping
        );
        assert_eq!(
            HangTimes::from_data(p, s(9), g, t).unwrap_err(),
            PolicyRefused::NoBeat
        );
        assert_eq!(
            HangTimes::from_data(p, b, s(89), t).unwrap_err(),
            PolicyRefused::NoProgress
        );
        assert_eq!(
            HangTimes::from_data(p, b, g, s(9)).unwrap_err(),
            PolicyRefused::NoTick
        );
    }

    #[test]
    fn the_ping_floor_is_the_beat_cadence_and_passes() {
        assert_eq!(FLOOR_PING, EVERY);
        assert!(HangTimes::from_data(FLOOR_PING, s(10), s(90), s(10)).is_ok());
    }

    #[test]
    fn no_beat_holds_three_pings_at_the_edge() {
        // 3 x 4 s = 12 s: exactly on the ratio passes, one millisecond below is refused.
        assert!(HangTimes::from_data(s(4), s(12), s(90), s(10)).is_ok());
        assert_eq!(
            HangTimes::from_data(
                s(4),
                s(12).checked_sub(Duration::from_millis(1)).expect("12 s"),
                s(90),
                s(10)
            )
            .unwrap_err(),
            PolicyRefused::NoBeatBelowThreePings
        );
        // The old rule ("ping below no_beat") is not enough: 4 s against 10 s is one slow answer from a hang verdict.
        assert_eq!(
            HangTimes::from_data(s(4), s(10), s(90), s(10)).unwrap_err(),
            PolicyRefused::NoBeatBelowThreePings
        );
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

    #[test]
    fn a_program_constant_at_the_floor_compiles_and_below_it_panics() {
        const OWN: HangTimes = HangTimes::at_least_floor(s(2), s(10), s(90), s(10));
        assert_eq!(OWN.no_beat(), s(10));
        let below =
            std::panic::catch_unwind(|| HangTimes::at_least_floor(s(2), s(9), s(90), s(10)));
        assert!(below.is_err());
    }
}
