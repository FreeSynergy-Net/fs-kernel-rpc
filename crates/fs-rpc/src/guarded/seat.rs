//! The seat of a connection and step (2b): what the profile of the run allows, asked BEFORE the rules of the module.
//!
//! Pattern: Template Method step (one more step in the order of `steps.rs`) + Typestate (`Asked` -> `Cleared`, from the contract) -
//! the permit is read through the port `Permits`, counted and checked as ONE step, its conditions are asked, and the command goes on
//! only against a `Cleared` made for exactly this command. Deviation: the conditions are not asked yet (see `ask_conditions`).
//!
//! The profile is fixed when the connection is made ([`Guarded::connect_run`](super::Guarded::connect_run)) and is never read from a
//! call. A seat that is not a person and has no profile gets the empty permit: refused, for a listed and an unlisted command.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use std::cell::RefCell;

use fs_interfaces::module::{Actor, Caller as WhoCaller, Context, ModuleCore, Refusal};
use fs_interfaces::object::{Answer, Asked, Command, Permit, ProfileRef, STEPS, Stamped, Used};
use fs_types::Utc;

use super::conn::Conn;
use super::ports::Ports;
use crate::transport::Caller;

impl Ports {
    /// Pattern: Factory Method - THE seat of a connection: its [`Context`], for every door that serves one (the form door
    /// [`Guarded`](super::Guarded) and a module's own contract). Built from the connection alone, once, by whoever makes the
    /// connection; `run` is the profile of a seat made for a run, never something a call says. `None`: the connection has no known
    /// person, the door refuses it everything (fail closed). This is the seat only: step (2b) is asked by `Guarded`.
    #[must_use]
    pub fn seat(&self, caller: &Caller, run: Option<ProfileRef>) -> Option<Context> {
        let person = self.person.person(caller)?;
        let who = WhoCaller::Connection {
            system_id: caller.id().to_owned(),
            system_name: caller.name().map(str::to_owned),
        };
        let cx = Context::from_connection(who, self.actor.actor(caller), person);
        Some(match run {
            Some(profile) => cx.in_run(profile),
            None => cx,
        })
    }
}

/// Pattern: Value Object (a counter) - what the run of a connection used so far. The profile itself is NOT here: it sits in the
/// `Context` of the connection (`Context::run`, set once by `connect_run`), so the module sees it too. The counter is kept here,
/// at the receiving end, and never sent by the run.
#[derive(Default)]
pub(super) struct Seat {
    used: RefCell<Used>,
}

impl Seat {
    /// COUNT one step and CHECK the permit in ONE call with no `await` between: two commands of one run cannot both pass at
    /// limit - 1 (the connection is served in one `LocalSet`, so nothing runs between the two lines).
    /// A refused command still counts its step (the count comes first, as `Budget::covers` expects): probing costs budget.
    fn count_and_check<'p>(
        &self,
        permit: &'p Permit,
        sent: &Stamped,
    ) -> Result<Asked<'p>, Refusal> {
        let mut used = self.used.borrow_mut();
        used.count(STEPS, 1);
        permit.check(sent, &used)
    }
}

/// The answer to every condition of a permit: `Open`. `Guarded` has no maker registry and no `Dispatch` to build and ask a
/// `ConditionSpec` yet, and `Open` counts as `No`: a permit with a condition clears nothing until conditions can be asked (fail closed).
fn ask_conditions(asked: &Asked<'_>) -> Vec<Answer> {
    vec![Answer::Open; asked.conditions().len()]
}

impl<M: ModuleCore> Conn<M> {
    /// Step (2b) for the command `command`. A seat without a profile: a person is unchanged, anyone else gets the empty permit.
    /// A seat with a profile: unknown or unreadable profile = refused; then count + check, the conditions, and the go-ahead for THIS
    /// command ([`Cleared::is_for`](fs_interfaces::object::Cleared::is_for)).
    pub(super) async fn seat_clears(
        &self,
        cx: &Context,
        command: &str,
        at: Utc,
    ) -> Result<(), Refusal> {
        let Some(profile) = &cx.run else {
            if cx.actor == Actor::Person {
                return Ok(());
            }
            let sent = Command::new("", "", command).stamped_by_connection(cx.clone(), at);
            return Err(Permit::empty()
                .check(&sent, &Used::default())
                .err()
                .unwrap_or_else(|| Refusal::forbidden("no-profile")));
        };
        let permit = self.ports.permits.permit(profile).await?;
        let sent = Command::new("", "", command).stamped_by_run(cx.clone(), at, profile.clone());
        let asked = self.seat.count_and_check(&permit, &sent)?;
        let answers = ask_conditions(&asked);
        let cleared = asked.answered(&answers)?;
        if !cleared.is_for(&sent) {
            return Err(Refusal::forbidden("outside-profile"));
        }
        Ok(())
    }
}
