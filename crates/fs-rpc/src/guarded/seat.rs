//! The seat of a connection and step (2b): what the profile of the run allows, asked BEFORE the rules of the module.
//!
//! Pattern: Factory Method ([`Ports::seat`]) + Template Method step ([`Ports::clears`], one more step in the order of `steps.rs`)
//! + Typestate (`Asked` -> `Cleared`, from the contract). Deviation: none.
//!
//! Both are for EVERY door that serves a connection - the form door `Guarded` and a module's own contract: make the seat once
//! when the connection is made, keep it until the connection ends, and ask `clears` before every call.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_interfaces::module::kinds;
use std::cell::RefCell;
use std::rc::Rc;

use fs_interfaces::module::{
    Actor, Caller as WhoCaller, Claimed, CommandFacts, Connection, Context, Declaration,
    Invocation, Refusal, Value,
};
use fs_interfaces::object::{Command, Permit, ProfileRef, Stamped, Used};
use fs_types::{BasicValue, CheckedName, PersonArt, PersonRef, Reference, Utc};

use super::WATCH_COMMAND;
use super::conditions::{ABOUT_RUN, ABOUT_SENDER};
use super::exits::leaving;
use super::neighbour::NEIGHBOUR_READ;
use super::own_words::own_words;
use super::ports::{ActorOfConnection, AllBots, Ports};
use super::published::Published;
use super::run::Run;
use crate::ProviderName;
use crate::transport::Caller;

#[cfg(test)]
thread_local! {
    /// Every stamp [`Seat::stamp`] made on this thread, for the row "one stamp per command".
    pub(super) static MADE: RefCell<Vec<Stamped>> = const { RefCell::new(Vec::new()) };
}

/// Pattern: RAII guard - the seat of ONE connection: its [`Context`], its run (if it belongs to one) and the living
/// [`Connection`] the context is tied to. Dropping the seat ends the connection for everything that asks `Context::link`.
/// Not `Clone`: one connection, one seat.
pub struct Seat {
    cx: RefCell<Context>,
    run: Option<Rc<Run>>,
    /// The profile and the bound of a link that is no run (a read link between modules).
    standing: Option<Standing>,
    connection: Connection,
}

/// Pattern: Value Object - what a read link is held to: the shipped profile and the records it may be shown.
struct Standing {
    profile: ProfileRef,
    published: Published,
}

impl Seat {
    /// The bound of a read link between modules; `None` for every other seat.
    pub(super) fn bound(&self) -> Option<&Published> {
        self.standing.as_ref().map(|standing| &standing.published)
    }

    /// Whether the door may show `record` on this seat at all. The rules of the module are asked besides, never instead.
    pub(super) fn shows(&self, record: &str) -> bool {
        self.bound().is_none_or(|published| published.shows(record))
    }

    /// The context a module is handed.
    #[must_use]
    pub fn context(&self) -> Context {
        self.cx.borrow().clone()
    }

    /// THE stamp of `what` on this connection, the one place of fs-rpc that makes one: kind and activity from the declared
    /// `facts` (never empty: a [`Declaration`] refuses that), the trail of the seat's run (empty without a run - never anything
    /// a caller sent), the context of the connection, the instant the call is asked for.
    pub(crate) fn stamp(&self, facts: &CommandFacts, what: Invocation, at: Utc) -> Stamped {
        let trail = self
            .run
            .as_deref()
            .map(|run| run.trail().clone())
            .unwrap_or_default();
        let mut command = Command::new(facts.kind.clone(), &facts.activity, &facts.key);
        command.what = what;
        let stamped = command
            .under(trail)
            .stamped_by_connection(self.context(), at);
        #[cfg(test)]
        MADE.with_borrow_mut(|made| made.push(stamped.clone()));
        stamped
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
        self.seat_asking(self.actor.as_ref(), caller, run)
    }

    /// The seat of a read link between modules: a BOT standing for NOBODY (a random reference of its own, so no rule that
    /// goes by person gives it anybody's view), under the shipped profile `neighbour-read` (stamped here, never named by a
    /// caller), held to `published`, its caller named by the holder's key. `None`: `caller` has no known person.
    pub(super) fn neighbour_seat(
        &self,
        caller: &Caller,
        held_by: &ProviderName,
        published: Published,
    ) -> Option<Seat> {
        let mut seat = self.bot_seat(caller)?;
        let profile = ProfileRef::named(NEIGHBOUR_READ).ok()?;
        let who = WhoCaller::Connection {
            system_id: caller.id().to_owned(),
            system_name: Some(held_by.as_str().to_owned()),
        };
        let nobody = PersonRef {
            id: Reference::parse(&format!("urn:uuid:{}", uuid::Uuid::new_v4())).ok()?,
            art: PersonArt::Person,
            abzug: None,
        };
        let cx = Context::from_connection(who, Actor::Bot, nobody)
            .over(&seat.connection)
            .in_run(profile.clone());
        seat.cx = RefCell::new(cx);
        seat.standing = Some(Standing { profile, published });
        Some(seat)
    }

    /// A seat without a run that is a BOT whatever the actor source of these ports says: for a link between modules.
    pub(crate) fn bot_seat(&self, caller: &Caller) -> Option<Seat> {
        self.seat_asking(&AllBots, caller, None)
    }

    fn seat_asking(
        &self,
        actors: &dyn ActorOfConnection,
        caller: &Caller,
        run: Option<Rc<Run>>,
    ) -> Option<Seat> {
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
            None => actors.actor(caller),
        };
        let connection = Connection::new();
        let mut cx = Context::from_connection(who, actor, person).over(&connection);
        if let Some(run) = &run {
            cx = cx.in_run(run.profile().clone());
        }
        Some(Seat {
            cx: RefCell::new(cx),
            run,
            standing: None,
            connection,
        })
    }

    /// Step (2b) for one of the wrapper's OWN words on `seat`: `form.read`, `change.watch`, `change.revert`, `run.start`.
    /// A key of a module is asked with [`clears_declared`](Self::clears_declared).
    ///
    /// # Errors
    /// `unknown-command` 404: not a word of the wrapper; `forbidden`: outside the profile, or `run-seat` (a run gets no
    /// `change.watch`, whatever its profile lists).
    pub async fn clears(&self, seat: &Seat, command: &str, at: Utc) -> Result<(), Refusal> {
        self.clears_declared(seat, own_words(), command, at).await
    }

    /// Step (2b) for the door of a module's OWN contract: `command` is the capability key the module's `commands.json` gives
    /// that call, `declared` the module's declaration ([`ModuleRead::declared`](fs_interfaces::module::ModuleRead::declared)).
    /// A contract method without a declared command is not served, and none with a `sees` parameter: this step gets no
    /// arguments and no proofs, so it can show nothing.
    ///
    /// # Errors
    /// `unknown-command` 404: not declared; `unsupported` 501: the command declares a `sees` parameter;
    /// `forbidden`: `human-only`, outside the profile, or `run-seat` (`change.watch` on a seat of a run).
    pub async fn clears_declared(
        &self,
        seat: &Seat,
        declared: &Declaration,
        command: &str,
        at: Utc,
    ) -> Result<(), Refusal> {
        let out = self.declared_steps(seat, declared, command, at).await;
        out.map_err(leaving)
    }

    async fn declared_steps(
        &self,
        seat: &Seat,
        declared: &Declaration,
        command: &str,
        at: Utc,
    ) -> Result<(), Refusal> {
        let facts = declared.admit(command, &seat.context())?;
        if !facts.sees.is_empty() {
            return Err(Refusal::saying(&kinds::UNSUPPORTED, "sees"));
        }
        let mut what = Invocation::default();
        command.clone_into(&mut what.command);
        let stamped = seat.stamp(facts, what, at);
        // Version 1 (S-1): a run watches nothing. A pushed change is counted against no budget and reads no permit again,
        // so a spent or narrowed run would go on hearing. Refused before a step is charged, as the proof door refuses a run.
        if command == WATCH_COMMAND && seat.run().is_some() {
            return Err(Refusal::forbidden("run-seat"));
        }
        self.clears_stamp(seat, &stamped).await
    }

    /// Step (2b) for `stamped`, made on `seat` ([`Seat::stamp`]). A seat without a run: a person is unchanged, anyone else gets the empty
    /// permit. A seat of a run: the permits of its lineage (unknown or unreadable = refused), one step charged and checked,
    /// the conditions asked, and the go-ahead for THIS command ([`Cleared::is_for`](fs_interfaces::object::Cleared::is_for)).
    ///
    /// # Errors
    /// `forbidden`: outside the profile.
    pub(crate) async fn clears_stamp(&self, seat: &Seat, stamped: &Stamped) -> Result<(), Refusal> {
        let (cx, at) = (stamped.who(), stamped.at());
        let Some(run) = seat.run() else {
            if cx.actor() == Actor::Person {
                return Ok(());
            }
            if let Some(standing) = &seat.standing {
                return self.clears_standing(&standing.profile, stamped).await;
            }
            return Err(Permit::empty()
                .check(stamped, &Used::default())
                .err()
                .unwrap_or_else(|| Refusal::forbidden("no-profile")));
        };
        let permits = run.permits(self.permits.as_ref()).await?;
        let used = run.charge(&permits)?;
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
            None => vec![fs_interfaces::object::Answer::Open; asked.conditions().len()],
        };
        let cleared = asked.answered(&answers)?;
        if !cleared.is_for(stamped) {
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
        let open = vec![fs_interfaces::object::Answer::Open; asked.conditions().len()];
        if !asked.answered(&open)?.is_for(stamped) {
            return Err(Refusal::forbidden("outside-profile"));
        }
        Ok(())
    }
}
