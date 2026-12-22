//! What the connection tells about the caller: ports of the wrapper.
//!
//! Pattern: Strategy (the ports) + Null object that fails closed. The answers come from the CONNECTION (the system says who),
//! never from an argument of a call.

use fs_kernel_interfaces::module::{Actor, Refusal};
use fs_kernel_interfaces::object::{Permit, Permits, ProfileRef, Reply, Router};
use std::rc::Rc;

use fs_kernel_interfaces::owner::{LocalOwner, OwnerProblem};
use fs_kernel_types::PersonRef;

use super::ai::{AiOff, AiSwitch, EveryFieldSecret, SecretMarks, StopKi, StopKiPulled};
use super::conditions::Conditions;
use super::run_ids::{RandomRunIds, RunIds};
use super::seat_profiles::SeatProfiles;
use std::sync::Arc;

use fs_kernel_types::Clock;

use crate::clock::system_clock;
use crate::transport::own_user_id;
use fs_kernel_way::Caller;

/// Pattern: Strategy - the person a connection acts for, from the connection alone.
pub trait PersonOfConnection {
    /// The person of `caller`'s connection, or `None` if it is not known: the connection then gets nothing (fail closed).
    fn person(&self, caller: &Caller) -> Option<PersonRef>;
}

impl<F: Fn(&Caller) -> Option<PersonRef>> PersonOfConnection for F {
    fn person(&self, caller: &Caller) -> Option<PersonRef> {
        self(caller)
    }
}

/// Pattern: Strategy - who acts on a connection: a person or a bot, from the connection alone.
pub trait ActorOfConnection {
    /// Anything that is not proven a person must be [`Actor::Bot`].
    fn actor(&self, caller: &Caller) -> Actor;
}

impl<F: Fn(&Caller) -> Actor> ActorOfConnection for F {
    fn actor(&self, caller: &Caller) -> Actor {
        self(caller)
    }
}

/// The default: no connection is proven a person, so every one is a bot (fail closed).
#[derive(Clone, Copy, Debug, Default)]
pub struct AllBots;

impl ActorOfConnection for AllBots {
    fn actor(&self, _: &Caller) -> Actor {
        Actor::Bot
    }
}

/// Pattern: Strategy (a constant) - the actor the composition root names for ONE link it hands out itself (a linked link:
/// there is no socket to ask who is on it). Deviation: not read from the connection. Whoever holds such a link IS that actor,
/// so a link named a person is never given to an AI front (MCP included) or to a run.
#[derive(Clone, Copy, Debug)]
pub struct FixedActor(pub Actor);

impl ActorOfConnection for FixedActor {
    fn actor(&self, _: &Caller) -> Actor {
        self.0
    }
}

/// The ports of a [`Guarded`](super::Guarded) module.
#[non_exhaustive]
pub struct Ports {
    /// Person or bot.
    pub actor: Box<dyn ActorOfConnection>,
    /// The person behind the connection (a single place: the owner of the device; later from a token).
    pub person: Box<dyn PersonOfConnection>,
    /// Where the permit of a run's profile is read (step 2b). The default is [`NoPermits`]: nothing is allowed by silence.
    pub permits: Box<dyn Permits>,
    /// How the conditions of a permit are asked. `None` (the default): every condition is `Open`, so a permit with a
    /// condition clears nothing.
    pub conditions: Option<Conditions>,
    /// The names of the runs this door starts. The default is [`RandomRunIds`].
    pub run_ids: Box<dyn RunIds>,
    /// The "now" of this door: what the rules are asked for and what a change is stamped with. The default is the clock of the system.
    pub clock: Arc<dyn Clock>,
    /// The owners the door redeems proofs at, found by the KIND of the object ([`with_owners`](Self::with_owners)). Not
    /// readable from outside: a module that holds its ports cannot redeem through them. The default knows no owner.
    pub(crate) owners: Rc<Router>,
    /// Who may call which seat-only command (`seat.<provider>`): the door's OWN data, never read from `permits`, so no store
    /// (which a person may write) can grant a module seat anything. Empty by default: no module may call any seat-only command.
    pub(crate) seat_profiles: SeatProfiles,
    /// The human-only switch `fs.mcp.enabled`: off by default, so no AI seat is made.
    pub(crate) ai_switch: Box<dyn AiSwitch>,
    /// STOP KI: pulled by default, so no AI seat is made until the host says it is free.
    pub(crate) stop_ki: Box<dyn StopKi>,
    /// Which fields are secret: every field is, by default (an AI seat is shown no value until the host says which are not).
    pub(crate) secret_marks: Box<dyn SecretMarks>,
}

impl Ports {
    /// Ports from an actor source and a person source.
    #[must_use]
    pub fn new(
        actor: impl ActorOfConnection + 'static,
        person: impl PersonOfConnection + 'static,
    ) -> Self {
        Self {
            actor: Box::new(actor),
            person: Box::new(person),
            permits: Box::new(NoPermits),
            conditions: None,
            run_ids: Box::new(RandomRunIds),
            clock: system_clock(),
            owners: Rc::default(),
            seat_profiles: SeatProfiles::default(),
            ai_switch: Box::new(AiOff),
            stop_ki: Box::new(StopKiPulled),
            secret_marks: Box::new(EveryFieldSecret),
        }
    }

    /// The same ports, asking `switch` (the human-only key `fs.mcp.enabled`) whether an AI seat may exist. Chosen by the host,
    /// never by a caller. Without it: off.
    #[must_use]
    pub fn with_ai_switch(mut self, switch: impl AiSwitch + 'static) -> Self {
        self.ai_switch = Box::new(switch);
        self
    }

    /// The same ports, asking `stop` whether STOP KI is pulled. Without it: pulled.
    #[must_use]
    pub fn with_stop_ki(mut self, stop: impl StopKi + 'static) -> Self {
        self.stop_ki = Box::new(stop);
        self
    }

    /// The same ports, striking the fields `marks` calls secret from every page an AI seat reads. Without it: every field.
    #[must_use]
    pub fn with_secret_marks(mut self, marks: impl SecretMarks + 'static) -> Self {
        self.secret_marks = Box::new(marks);
        self
    }

    /// May an AI seat exist now: the switch is on AND STOP KI is not pulled.
    pub(crate) fn ai_open(&self) -> bool {
        self.ai_switch.on() && !self.stop_ki.pulled()
    }

    /// The same ports, redeeming the proofs for objects of OTHER modules at `owners`: per kind the redeem-only link
    /// ([`Redeemer`](crate::Redeemer)) of the module that owns it. Given by the composition root; without it every such
    /// object is `not-shown`.
    #[must_use]
    pub fn with_owners(mut self, owners: Router) -> Self {
        self.owners = Rc::new(owners);
        self
    }

    /// The same ports, asking the conditions of a permit through `conditions`.
    #[must_use]
    pub fn with_conditions(mut self, conditions: Conditions) -> Self {
        self.conditions = Some(conditions);
        self
    }

    /// The same ports, asking `clock` for "now". Chosen by the program that builds the door, never by a caller.
    #[must_use]
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    /// The same ports, naming new runs from `run_ids` (see the duties of [`RunIds`]).
    #[must_use]
    pub fn with_run_ids(mut self, run_ids: impl RunIds + 'static) -> Self {
        self.run_ids = Box::new(run_ids);
        self
    }

    /// The same ports, with the shipped data of the module seats: who may call which seat-only command. The only source of
    /// the permit of a module seat; empty (the default) = no module seat may call anything.
    #[must_use]
    pub fn with_seat_profiles(mut self, seat_profiles: SeatProfiles) -> Self {
        self.seat_profiles = seat_profiles;
        self
    }

    /// The same ports, reading the permit of a run's profile from `permits` (the store of the subject `run`).
    #[must_use]
    pub fn with_permits(mut self, permits: impl Permits + 'static) -> Self {
        self.permits = Box::new(permits);
        self
    }
}

/// Pattern: Null Object that fails closed - no profile is known: every permit is refused (never `Permit::empty` by silence).
/// The default of [`Ports`], so a host that has not wired a store of profiles lets no run through.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoPermits;

impl Permits for NoPermits {
    fn permit<'a>(&'a self, _: &'a ProfileRef) -> Reply<'a, Permit> {
        Box::pin(std::future::ready(Err(Refusal::forbidden(
            "unknown-profile",
        ))))
    }
}

/// Pattern: Strategy (a constant) - the person is the same for every connection: a module that is held in the program itself
/// ([`hold_in_process`](crate::hold_in_process)) has one caller, the person of the device. Deviation: not read from the
/// connection, because there is no socket to read it from; the person is fixed by the program that builds the ports.
#[derive(Clone, Debug)]
pub struct FixedPerson(pub PersonRef);

impl PersonOfConnection for FixedPerson {
    fn person(&self, _: &Caller) -> Option<PersonRef> {
        Some(self.0.clone())
    }
}

/// Pattern: Adapter (`LocalOwner` -> `PersonOfConnection`) - on a single place (ADR 0090) every connection the transport admits acts for
/// the one owner of the device. The owner is read ONCE, in the constructor; no owner is no start (the constructor says why). Open card:
/// uid <-> anchor before V1 (then the person comes from the connection, not from the place).
#[derive(Clone, Debug)]
pub struct LocalPerson(PersonRef);

impl LocalPerson {
    /// Read the owner of `owner` once.
    ///
    /// # Errors
    /// The [`OwnerProblem`] of the source (no "me", unreachable, invalid): the program must not start then.
    pub fn new(owner: &dyn LocalOwner) -> Result<Self, OwnerProblem> {
        owner.owner().map(Self)
    }
}

impl PersonOfConnection for LocalPerson {
    fn person(&self, _: &Caller) -> Option<PersonRef> {
        Some(self.0.clone())
    }
}

/// Is the id of a caller something an actor can be made of: not empty, and only letters, digits, `-`, `_`, `.` (a Unix user id, a Windows
/// SID)?
#[must_use]
pub fn id_usable(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// Pattern: Strategy - a connection of the service's own OS user ([`own_user_id`]) is a person, every other one a bot, also where
/// the system does not say who runs the service (fail closed). The shape of an id proves nothing. Not the default (that is
/// [`AllBots`]): the host chooses it on purpose (ADR 0054 open point 1: a program that runs as that user is a person for the
/// module, not prevented and not claimed).
#[derive(Clone, Copy, Debug, Default)]
pub struct OsUserIsPerson;

impl ActorOfConnection for OsUserIsPerson {
    fn actor(&self, caller: &Caller) -> Actor {
        if own_user_id().is_some_and(|me| me == caller.id()) {
            Actor::Person
        } else {
            Actor::Bot
        }
    }
}
