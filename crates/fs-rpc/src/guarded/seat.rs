//! The seat of a connection and step (2b): what the profile of the run allows, asked BEFORE the rules of the module.
//!
//! Pattern: Factory Method ([`Ports::seat`]) + Template Method step ([`Ports::clears`], one more step in the order of `steps.rs`)
//! + Typestate (`Asked` -> `Cleared`, from the contract). Deviation: none.
//!
//! Both are for EVERY door that serves a connection - the form door `Guarded` and a module's own contract: make the seat once
//! when the connection is made, keep it until the connection ends, and ask `clears` before every call.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_kernel_interfaces::module::kinds;
use std::cell::RefCell;
use std::rc::Rc;

use fs_kernel_interfaces::module::{
    Actor, Caller as WhoCaller, Claimed, CommandFacts, Connection, Context, Declaration,
    Invocation, Refusal,
};
use fs_kernel_interfaces::object::{Command, ProfileRef, Stamped};
use fs_types::{PersonRef, Utc};

use super::WATCH_COMMAND;
use super::ai::{AI_READER, AiName};
use super::attested::Attested;
use super::exits::leaving;
use super::initiator::initiator_of;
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
    pub(super) run: Option<Rc<Run>>,
    /// The profile and the bound of a link that is no run (a read link between modules).
    pub(super) standing: Option<Standing>,
    /// The AI this seat was narrowed to (`Ports::narrow_to_ai`); `None` for every other seat. Attribution only.
    pub(super) ai: Option<AiName>,
    /// The peer this seat was made for: a wire `narrowToAi` narrows from it (the person is looked up again, never taken from a call).
    /// `None` for the in-process link of a run: nobody names a caller there, and such a seat is never narrowed.
    pub(super) caller: Option<Caller>,
    /// Kept alive for the life of the seat: the context ties to it (`Context::link`); dropping the seat ends the connection.
    _connection: Connection,
}

/// Pattern: Value Object - what a read link is held to: the shipped profile and the records it may be shown.
pub(super) struct Standing {
    pub(super) profile: ProfileRef,
    /// The records of a read link; `None` for an AI seat, which is bound by its profile and the rules of the module alone.
    pub(super) published: Option<Published>,
}

impl Seat {
    /// The bound of a read link between modules; `None` for every other seat.
    pub(super) fn bound(&self) -> Option<&Published> {
        self.standing
            .as_ref()
            .and_then(|standing| standing.published.as_ref())
    }

    /// The AI this seat was narrowed to, `None` for any other seat.
    #[must_use]
    pub fn ai(&self) -> Option<&AiName> {
        self.ai.as_ref()
    }

    /// An AI seat reads through a declared read word and nothing else: `Ok` for a seat that is no AI and for a read word; else
    /// (a write word, and `form.read` too, which would open every form of the module) `forbidden` `ai-read-only`, whatever the
    /// profile lists. Asked AFTER the audience of the command (a people-only word says `human-only` first).
    pub(super) fn reads_only(&self, facts: &CommandFacts) -> Result<(), Refusal> {
        if self.ai.is_none() || facts.reads.is_some() {
            return Ok(());
        }
        Err(Refusal::forbidden("ai-read-only"))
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
        self.seat_attested(caller, run, None)
    }

    /// [`seat`](Self::seat) for a connection whose HOST attests what it proved about the peer (`attested`), the ONE entry that
    /// applies it ([`Attested`]): a program makes the context `of_program`; a module makes a seat of that module, a BOT
    /// standing for nobody, held to `seat.<provider>`, with NO run (`None` for a run: fail closed). The
    /// door never reads either from the wire; `None` = the host proved nothing, so there is no program and no module seat.
    #[must_use]
    pub fn seat_attested(
        &self,
        caller: &Caller,
        run: Option<Rc<Run>>,
        attested: Option<Attested>,
    ) -> Option<Seat> {
        self.seat_asking(self.actor.as_ref(), caller, run, attested)
    }

    /// The seat of a read link between modules: the seat of the module `held_by` made by the ONE stamp site
    /// ([`seat_attested`](Self::seat_attested), `Attested::Module`: a BOT standing for NOBODY), plus what makes it a READ link:
    /// the reserved run name `neighbour-read` on the context (stamped here, never named by a caller; [`NeighbourMark`](super::neighbour::NeighbourMark)
    /// reads it) and a standing under that shipped profile, held to `published`. Step (2b) asks the standing FIRST and decides by
    /// it alone; the module seat `seat.<held_by>` is never asked for it. `None`: `caller` has no known person, or `held_by`
    /// maps to no profile name.
    pub(super) fn neighbour_seat(
        &self,
        caller: &Caller,
        held_by: &ProviderName,
        published: Published,
    ) -> Option<Seat> {
        let profile = ProfileRef::named(NEIGHBOUR_READ).ok()?;
        let attested = Attested::Module(held_by.clone());
        let mut seat = self.seat_asking(&AllBots, caller, None, Some(attested))?;
        let cx = seat.context().in_run(profile.clone());
        seat.cx = RefCell::new(cx);
        seat.standing = Some(Standing {
            profile,
            published: Some(published),
        });
        Some(seat)
    }

    /// A seat without a run that is a BOT whatever the actor source of these ports says: for a link between modules.
    pub(crate) fn bot_seat(&self, caller: &Caller) -> Option<Seat> {
        self.seat_asking(&AllBots, caller, None, None)
    }

    pub(super) fn seat_asking(
        &self,
        actors: &dyn ActorOfConnection,
        caller: &Caller,
        run: Option<Rc<Run>>,
        attested: Option<Attested>,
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
        self.seat_made(who, Some(caller.clone()), (actor, person), run, attested)
    }

    /// The in-process link of `run`: the seat made from the run ALONE (its person, a BOT, its initiator, its profile, its one
    /// shared budget; the run mark of THIS run). No caller anywhere: nothing measured, nothing named. `None`: the run is ended.
    /// Never served on a listener: only [`Guarded::connect_run_link`](super::Guarded::connect_run_link) calls it.
    pub(super) fn run_link_seat(&self, run: &Rc<Run>) -> Option<Seat> {
        // The contract's `Context` needs some origin; this one names the run and no system user.
        let who = WhoCaller::Connection {
            system_id: format!("run-link:{}", run.id()),
            system_name: None,
        };
        let person = run.person().clone();
        self.seat_made(who, None, (Actor::Bot, person), Some(run.clone()), None)
    }

    /// THE one place a seat is built, whatever made the connection: the person-port check against a caller is the part of
    /// [`seat_asking`](Self::seat_asking) that stays there.
    fn seat_made(
        &self,
        who: WhoCaller,
        caller: Option<Caller>,
        (actor, person): (Actor, PersonRef),
        run: Option<Rc<Run>>,
        attested: Option<Attested>,
    ) -> Option<Seat> {
        if run.as_ref().is_some_and(|r| r.is_ended()) {
            return None;
        }
        let connection = Connection::new();
        let initiator = initiator_of(run.as_deref(), attested.as_ref(), actor);
        let ai = match &attested {
            Some(Attested::Ai(name)) => Some(name.clone()),
            _ => None,
        };
        let mut cx = Attested::context_for(
            attested,
            who,
            (actor, person),
            &connection,
            run.as_deref(),
            self.ai_open(),
        )?
        .started_by(initiator);
        if let Some(run) = &run {
            cx = cx.in_run(run.profile().clone()).with_run_mark(run.mark()?);
        }
        // The profile of an AI seat is picked HERE, from data; the connection names none.
        let standing = ai
            .is_some()
            .then(|| ProfileRef::named(AI_READER).ok())
            .flatten();
        if ai.is_some() && standing.is_none() {
            return None;
        }
        // The stamp carries the profile of a seat that is held to one (`Permit::check` reads it from the run of the stamp): the
        // name is reserved (`seat.` prefix), so no run of a caller can carry it.
        if let Some(profile) = &standing {
            cx = cx.in_run(profile.clone());
        }
        Some(Seat {
            cx: RefCell::new(cx),
            run,
            standing: standing.map(|profile| Standing {
                profile,
                published: None,
            }),
            ai,
            caller,
            _connection: connection,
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
    /// that call, `declared` the module's declaration ([`ModuleRead::declared`](fs_kernel_interfaces::module::ModuleRead::declared)).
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
        seat.reads_only(facts)?;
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
}
