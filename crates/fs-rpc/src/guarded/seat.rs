//! The seat of a connection and step (2b): what the profile of the run allows, asked BEFORE the rules of the module.
//!
//! Pattern: Factory Method ([`Ports::seat`]) + Template Method step ([`Ports::clears`], one more step in the order of `steps.rs`)
//! + Typestate (`Asked` -> `Cleared`, from the contract). Deviation: none.
//!
//! Both are for EVERY door that serves a connection - the form door `Guarded` and a module's own contract: make the seat once
//! when the connection is made, keep it until the connection ends, and ask `clears` before every call.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use std::cell::RefCell;
use std::rc::Rc;

use fs_interfaces::module::{
    Actor, Caller as WhoCaller, Claimed, Connection, Context, Refusal, Value,
};
use fs_interfaces::object::{Command, Permit, Used};
use fs_types::{BasicValue, Utc};

use super::conditions::{ABOUT_RUN, ABOUT_SENDER};
use super::ports::Ports;
use super::run::Run;
use crate::transport::Caller;

/// Pattern: RAII guard - the seat of ONE connection: its [`Context`], its run (if it belongs to one) and the living
/// [`Connection`] the context is tied to. Dropping the seat ends the connection for everything that asks `Context::link`.
/// Not `Clone`: one connection, one seat.
pub struct Seat {
    cx: RefCell<Context>,
    run: Option<Rc<Run>>,
    _connection: Connection,
}

impl Seat {
    /// The context a module is handed.
    #[must_use]
    pub fn context(&self) -> Context {
        self.cx.borrow().clone()
    }

    /// The run of this seat.
    #[must_use]
    pub fn run(&self) -> Option<&Rc<Run>> {
        self.run.as_ref()
    }

    /// What the program says about itself (`introduce`): history and undo only, no right changes.
    pub fn introduce(&self, claimed: Claimed) {
        let with = self.context().with_claimed(claimed);
        *self.cx.borrow_mut() = with;
    }
}

impl Ports {
    /// THE seat of a connection, built from the connection alone, once, by whoever makes the connection; `run` is the run the
    /// connection was made for, never something a call says.
    ///
    /// A seat of a run is a BOT, whatever the system says about the process: a run is automation, so a `human only` command
    /// stays refused for it. `None`: the connection has no known person, or the run works for somebody else (fail closed).
    #[must_use]
    pub fn seat(&self, caller: &Caller, run: Option<Rc<Run>>) -> Option<Seat> {
        let person = self.person.person(caller)?;
        if run.as_ref().is_some_and(|r| *r.person() != person) {
            return None;
        }
        let who = WhoCaller::Connection {
            system_id: caller.id().to_owned(),
            system_name: caller.name().map(str::to_owned),
        };
        let actor = match run {
            Some(_) => Actor::Bot,
            None => self.actor.actor(caller),
        };
        let connection = Connection::new();
        // The ledger of THIS process: the generic core stamps only a context whose connection stands in it.
        self.seats.note(connection.link());
        let mut cx = Context::from_connection(who, actor, person).over(&connection);
        if let Some(run) = &run {
            cx = cx.in_run(run.profile().clone());
        }
        Some(Seat {
            cx: RefCell::new(cx),
            run,
            _connection: connection,
        })
    }

    /// Step (2b) for the command `command` on `seat`. A seat without a run: a person is unchanged, anyone else gets the empty
    /// permit. A seat of a run: the permits of its lineage (unknown or unreadable = refused), one step charged and checked,
    /// the conditions asked, and the go-ahead for THIS command ([`Cleared::is_for`](fs_interfaces::object::Cleared::is_for)).
    ///
    /// # Errors
    /// `forbidden`: outside the profile.
    pub async fn clears(&self, seat: &Seat, command: &str, at: Utc) -> Result<(), Refusal> {
        let cx = seat.context();
        let stamped = Command::new("", "", command).stamped_by_connection(cx.clone(), at);
        let Some(run) = seat.run() else {
            if cx.actor == Actor::Person {
                return Ok(());
            }
            return Err(Permit::empty()
                .check(&stamped, &Used::default())
                .err()
                .unwrap_or_else(|| Refusal::forbidden("no-profile")));
        };
        let permits = run.permits(self.permits.as_ref()).await?;
        let used = run.charge(&permits)?;
        let Some(permit) = permits.last() else {
            return Err(Refusal::forbidden("no-profile"));
        };
        let asked = permit.check(&stamped, &used)?;
        let answers = match &self.conditions {
            Some(conditions) => {
                let facts = [
                    Value::new(ABOUT_RUN, run.id()),
                    Value::new(ABOUT_SENDER, &cx.person.id.canonical()),
                ];
                conditions.ask(asked.conditions(), &facts, at).await
            }
            None => vec![fs_interfaces::object::Answer::Open; asked.conditions().len()],
        };
        let cleared = asked.answered(&answers)?;
        if !cleared.is_for(&stamped) {
            return Err(Refusal::forbidden("outside-profile"));
        }
        Ok(())
    }
}
