//! Step (2b), the part that reads the permit of the seat: what the profile of the run (or of the module seat) allows.
//!
//! Pattern: Template Method step (one more step in the order of `steps.rs`) over the port `Permits`. Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_kernel_interfaces::module::{Actor, ModuleSeat, Refusal, Value};
use fs_kernel_interfaces::object::{Permit, ProfileRef, Stamped, Used};

use super::conditions::{ABOUT_RUN, ABOUT_SENDER};
use super::ports::Ports;
use super::seat::Seat;
use fs_kernel_types::BasicValue as _;

impl Ports {
    /// Step (2b) for `stamped`, made on `seat` ([`Seat::stamp`]). A seat without a run: a person is unchanged, anyone else gets the empty
    /// permit. A seat of a run: the permits of its lineage (unknown or unreadable = refused), one step charged and checked,
    /// the conditions asked, and the go-ahead for THIS command ([`Cleared::is_for`](fs_kernel_interfaces::object::Cleared::is_for)).
    ///
    /// # Errors
    /// `forbidden`: outside the profile.
    pub(crate) async fn clears_stamp(&self, seat: &Seat, stamped: &Stamped) -> Result<(), Refusal> {
        self.clears_stamp_as(seat, stamped, true).await
    }

    /// Step (2b) as [`clears_stamp`](Self::clears_stamp), but `spend == false` charges NOTHING (the spend-free ask: the same
    /// refusals, for a seat of a run and for any other seat, so a question that creates no run never costs a step).
    pub(crate) async fn clears_stamp_as(
        &self,
        seat: &Seat,
        stamped: &Stamped,
        spend: bool,
    ) -> Result<(), Refusal> {
        let (cx, at) = (stamped.who(), stamped.at());
        // An AI seat lives only while the switch is on and STOP KI is free: asked at EVERY call, so turning either off ends
        // the seats that exist at their next call.
        if seat.ai().is_some() && !self.ai_open() {
            return Err(Refusal::forbidden("ai-off"));
        }
        let Some(run) = seat.run() else {
            if cx.actor() == Actor::Person {
                return Ok(());
            }
            // A read link between modules is held to ITS OWN profile and bound, and decided by it ALONE: a refusal is final,
            // it never falls through to `seat.<provider>` (no widening). It is a module seat too, so this comes first.
            if let Some(standing) = &seat.standing {
                return self.clears_standing(&standing.profile, stamped).await;
            }
            // A module seat is held to `seat.<provider>`, read at every call: it has no run, so the stamp carries no profile.
            if let Some(module) = cx.module_seat() {
                return self.clears_module(module, stamped);
            }
            return Err(Permit::empty()
                .check(stamped, &Used::default())
                .err()
                .unwrap_or_else(|| Refusal::forbidden("no-profile")));
        };
        // An ended run charges nothing and asks nothing: refused before its permits are read.
        if run.is_ended() {
            return Err(Refusal::forbidden("run-ended"));
        }
        let permits = run.permits(self.permits.as_ref()).await?;
        let used = if spend {
            run.charge(&permits)?
        } else {
            run.peek(&permits)?
        };
        let Some(permit) = permits.last() else {
            return Err(Refusal::forbidden("no-profile"));
        };
        let asked = permit.check(stamped, &used)?;
        let answers = match &self.conditions {
            Some(conditions) => {
                let facts = [
                    Value::new(ABOUT_RUN, run.id()),
                    Value::new(ABOUT_SENDER, &cx.person().id.canonical()),
                ];
                conditions.ask(asked.conditions(), &facts, at).await
            }
            None => vec![fs_kernel_interfaces::object::Answer::Open; asked.conditions().len()],
        };
        let cleared = asked.answered(&answers)?;
        if !cleared.is_for(stamped) {
            return Err(Refusal::forbidden("outside-profile"));
        }
        Ok(())
    }

    /// Step (2b) for a module seat: the door's own seat profiles ([`Ports::with_seat_profiles`]) must list the command; the store
    /// of permits is NEVER asked (a person may write a profile named `seat.x` there). Nothing is charged and no condition is
    /// asked. Not [`Permit::check`]: that reads the profile from the run of the stamp, and a module seat sits in no run (card:
    /// the contract's `Stamped::profile` should give the seat's).
    fn clears_module(&self, seat: &ModuleSeat, stamped: &Stamped) -> Result<(), Refusal> {
        if !self
            .seat_profiles
            .lists(seat.profile(), &stamped.command().what.command)
        {
            return Err(Refusal::forbidden("outside-profile"));
        }
        Ok(())
    }

    /// Step (2b) for a seat under a standing profile: the permit is read at every call, nothing is charged, and a
    /// condition (which nobody asks here) refuses.
    async fn clears_standing(
        &self,
        profile: &ProfileRef,
        stamped: &Stamped,
    ) -> Result<(), Refusal> {
        let permit = self.permits.permit(profile).await?;
        let asked = permit.check(stamped, &Used::default())?;
        let open = vec![fs_kernel_interfaces::object::Answer::Open; asked.conditions().len()];
        if !asked.answered(&open)?.is_for(stamped) {
            return Err(Refusal::forbidden("outside-profile"));
        }
        Ok(())
    }
}
