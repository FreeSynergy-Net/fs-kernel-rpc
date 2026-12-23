//! A handle that can be spent once, whose refusal is remembered.
//!
//! Pattern: State (held -> refused | ended) - a handle consumed by an end that was REFUSED must not turn into "ended already" on
//! the next call (that would fail open: nothing was ended). The first answer is the one every later call gets: a refusal stays a
//! refusal, an end stays an end. Used by the Windows instance (its process handle is consumed by `terminate`).

use std::cell::RefCell;
use std::io;

use fs_kernel_way::EndRefused;

/// The refusal as it was, kept so it can be answered again (`io::Error` cannot be cloned: its kind and text are).
enum Refusal {
    Unknown,
    OtherUser,
    OtherProgram,
    ThisProcess,
    System(io::ErrorKind, String),
}

impl Refusal {
    fn of(refused: &EndRefused) -> Self {
        match refused {
            EndRefused::Unknown => Self::Unknown,
            EndRefused::OtherUser => Self::OtherUser,
            EndRefused::OtherProgram => Self::OtherProgram,
            EndRefused::ThisProcess => Self::ThisProcess,
            EndRefused::System(e) => Self::System(e.kind(), e.to_string()),
        }
    }

    fn again(&self) -> EndRefused {
        match self {
            Self::Unknown => EndRefused::Unknown,
            Self::OtherUser => EndRefused::OtherUser,
            Self::OtherProgram => EndRefused::OtherProgram,
            Self::ThisProcess => EndRefused::ThisProcess,
            Self::System(kind, text) => EndRefused::System(io::Error::new(*kind, text.clone())),
        }
    }
}

enum State<H> {
    Held(H),
    Refused(Refusal),
    Ended,
}

/// Puts the state to a refused end when `end` unwinds (a panic) instead of returning.
struct OnUnwind<'a, H> {
    state: &'a RefCell<State<H>>,
    returned: bool,
}

impl<H> Drop for OnUnwind<'_, H> {
    fn drop(&mut self) {
        if !self.returned {
            *self.state.borrow_mut() = State::Refused(Refusal::of(&EndRefused::Unknown));
        }
    }
}

/// A handle `H` that an end consumes.
pub(crate) struct Spend<H>(RefCell<State<H>>);

impl<H> Spend<H> {
    /// Holds `handle`.
    pub(crate) const fn new(handle: H) -> Self {
        Self(RefCell::new(State::Held(handle)))
    }

    /// Runs `end` on the handle the first time and keeps its answer: later calls get the same answer without running `end` again.
    ///
    /// # Errors
    /// What `end` refused, now or at the first call.
    pub(crate) fn end(
        &self,
        end: impl FnOnce(H) -> Result<(), EndRefused>,
    ) -> Result<(), EndRefused> {
        let state = self.0.replace(State::Ended);
        match state {
            State::Held(handle) => {
                // an end that panics did not end anything: a later call must not be told "ended" (the state was set to Ended first)
                let mut unwinding = OnUnwind {
                    state: &self.0,
                    returned: false,
                };
                let answer = end(handle);
                unwinding.returned = true;
                if let Err(refused) = &answer {
                    *self.0.borrow_mut() = State::Refused(Refusal::of(refused));
                }
                answer
            }
            State::Refused(refusal) => {
                let again = refusal.again();
                *self.0.borrow_mut() = State::Refused(refusal);
                Err(again)
            }
            State::Ended => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use fs_kernel_way::EndRefused;

    use super::Spend;

    /// A refused end stays refused on the second call, and the end is not run again; an end that worked stays ended. Hand mutant
    /// (killed here): the handle is taken before the end and the refusal is not remembered (the second call answers `Ok`).
    #[test]
    fn an_end_that_panics_is_not_ended() {
        let spent = Spend::new(3_u32);
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ =
                spent.end(|_| -> Result<(), EndRefused> { panic!("the terminate closure panics") });
        }));
        assert!(panicked.is_err(), "the panic goes on");
        assert!(
            matches!(spent.end(|_| Ok(())), Err(EndRefused::Unknown)),
            "a later call said ended although the end never finished"
        );
    }

    #[test]
    fn a_refused_end_is_refused_again_and_an_ended_one_stays_ended() {
        let refused = Spend::new(1_u32);
        let runs = std::cell::Cell::new(0);
        for _ in 0..3 {
            let answer = refused.end(|_| {
                runs.set(runs.get() + 1);
                Err(EndRefused::OtherProgram)
            });
            assert!(
                matches!(answer, Err(EndRefused::OtherProgram)),
                "{answer:?}"
            );
        }
        assert_eq!(runs.get(), 1, "a refused end ran again");
        let ended = Spend::new(2_u32);
        assert!(ended.end(|_| Ok(())).is_ok());
        assert!(ended.end(|_| Err(EndRefused::Unknown)).is_ok());
    }

    #[test]
    fn a_refusal_of_the_system_keeps_its_kind_and_text() {
        let spent = Spend::new(());
        let first = spent.end(|()| {
            Err(EndRefused::System(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "no",
            )))
        });
        assert!(first.is_err());
        let Err(EndRefused::System(again)) = spent.end(|()| Ok(())) else {
            panic!("the refusal was lost")
        };
        assert_eq!(again.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(again.to_string().contains("no"));
    }
}
