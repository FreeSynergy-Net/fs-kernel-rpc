//! `SettingsService`: what a host says about its service - the ports, the clock, who is on a connection, whose settings these are.
//!
//! Pattern: Facade (see the module above) + Strategy (every field that is a port).

use std::sync::Arc;

use fs_kernel_way::Caller;
use fs_settings::Catalog;
use fs_kernel_types::{PersonRef, Utc};

use super::door::{LockRightsOfSeat, NobodyLocks, OwnerIsAdmin};
use crate::actor::{ActorOfConnection, FailClosed, OsUserIsPerson};

/// What the service is told about a `by` a client claims in `admin(by)`.
pub type ClaimNote = Arc<dyn Fn(&str) + Send + Sync>;

/// The person of a caller, from the connection alone (`None`: refused).
pub type PersonOf = Arc<dyn Fn(&Caller) -> Option<PersonRef> + Send + Sync>;

/// How the service names the OS user of a caller for the log.
pub type OsUserOf = Arc<dyn Fn(&Caller) -> Option<String> + Send + Sync>;

/// The service: which port it serves, and the clock, the OS user and the actor it knows.
pub struct SettingsService<S: ?Sized, I: ?Sized> {
    /// The person's settings.
    pub person: Arc<S>,
    /// `Some` only for `serve --instance` (admin calls); `None`: `admin` answers "not possible".
    pub instance: Option<Arc<I>>,
    /// The OS user of the caller for the log: the NAME the system has for `Caller` (display), the number (`Caller::id`) when it has none. One
    /// form. The caller comes from the system per connection ([`fs_kernel_way::Caller`]), never from a field of the client.
    pub os_user: OsUserOf,
    /// The actor of every admin call: derived from `Caller::id` ONLY (default `urn:fs:os-user:<id>`); never the `by` of the client, not the
    /// name (display), not the environment. An AI seat would be its own caller later.
    pub actor_of: Arc<dyn Fn(&Caller) -> fs_kernel_types::Reference + Send + Sync>,
    /// Called with the code (`caller-credentials`) of a connection the system could not name: nothing is served to it. Default: standard
    /// error.
    pub refused_note: Option<ClaimNote>,
    /// Called with the `by` a client claims in `admin(by)` (also an empty one). It is never the actor. The default writes the claim
    /// to standard error ([`crate::log_claim`]), so a forged claim is visible and never effective ([AKTEUR-AUS-VERBINDUNG]; `by`
    /// leaves the contract in 0.3); a host replaces it with its own log, `None` is silent (tests only).
    pub claimed_by: Option<ClaimNote>,
    /// The clock of the service (UTC ms); tests inject one.
    pub now: Arc<dyn Fn() -> Utc + Send + Sync>,
    /// Who acts on a connection, from the connection alone ([`ActorOfConnection`]). Default: [`FailClosed`], every connection is a bot, so a key
    /// declared `human_only` is invisible and untouchable on it (every way goes through `fs_settings::Surface`, in `service/guard.rs`).
    pub actors: Arc<dyn ActorOfConnection>,
    /// What the keys are (their `human_only`): the module's `Surface` decides with it. Without it a bot sees no key at all.
    pub catalog: Catalog,
    /// The person a connection acts for, from the connection alone. Default: `urn:fs:os-user:<id>` ([`crate::person_of`]).
    pub persons: PersonOf,
    /// Whose settings these are: only this person writes values and profiles. Default: the person of the OS user the service runs
    /// as; `None` = unknown, then nobody writes (fail closed).
    pub owner: Option<PersonRef>,
    /// Who holds the lock right of the instance layer. Default: [`NobodyLocks`].
    pub rights: Arc<dyn LockRightsOfSeat>,
}

impl<S: ?Sized, I: ?Sized> SettingsService<S, I> {
    /// [`Self::new`] for a host that says on purpose: every connection of the service's own OS user is a person ([`OsUserIsPerson`]; the
    /// transport admits that user only, ADR 0054 open point 1).
    #[must_use]
    pub fn new_os_user_is_person(person: Arc<S>, instance: Option<Arc<I>>) -> Self {
        Self {
            actors: Arc::new(OsUserIsPerson),
            rights: Arc::new(OwnerIsAdmin),
            ..Self::new(person, instance)
        }
    }

    /// A service over `person` (and `instance` when it is the instance service), with the system clock and the own OS user. No connection is a
    /// person ([`FailClosed`]): set `actors` (e.g. [`OsUserIsPerson`]) and `catalog`.
    #[must_use]
    pub fn new(person: Arc<S>, instance: Option<Arc<I>>) -> Self {
        Self {
            actors: Arc::new(FailClosed),
            catalog: Catalog::new(),
            person,
            instance,
            os_user: Arc::new(crate::identity::os_user_of),
            actor_of: Arc::new(crate::identity::actor_of),
            refused_note: Some(Arc::new(crate::identity::log_refused)),
            claimed_by: Some(Arc::new(crate::identity::log_claim)),
            now: Arc::new(system_now),
            persons: Arc::new(|c| Some(crate::identity::person_of(c))),
            owner: fs_rpc::own_user_id()
                .map(|id| crate::identity::person_of(&Caller::new(id, None))),
            rights: Arc::new(NobodyLocks),
        }
    }
}

fn system_now() -> Utc {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
    Utc::from_millis(ms)
}
