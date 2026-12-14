//! What the composition root of a linked program chooses, and the order the modules are made in.
//!
//! Pattern: Builder (the choices grow by appending) + a topological order over [`Maker::needs`].
//!
//! SECURITY: the defaults are closed. A link is a bot unless the root names its actor ([`Composition::with_link_actor`]), never
//! by the shape of an id; the owner of the device comes from the one module the root names, and from nothing else.

use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use fs_kernel_interfaces::object::Registry;
use fs_types::Utc;

use super::Maker;
use crate::transport::Caller;
use crate::{ActorOfConnection, AllBots, Attested};

/// The word the system id of a linked connection says. No rule grants anything by it.
pub(super) const IN_PROCESS: &str = "in-process";

type Places = Box<dyn Fn(&str) -> PathBuf + Send>;
type Actors = Arc<dyn ActorOfConnection + Send + Sync>;
type Now = Arc<dyn Fn() -> Utc + Send + Sync>;

/// Pattern: Builder - the choices of the composition root for [`hold_linked`](super::hold_linked). `Send`: they travel to
/// the module thread.
#[must_use]
pub struct Composition {
    pub(super) owner_from: String,
    pub(super) places: Places,
    actors: BTreeMap<String, Actors>,
    /// The user the root named ([`Composition::as_os_user`]).
    pub(super) own: Option<Caller>,
    pub(super) now: Option<Now>,
    window: Option<Attested>,
}

impl Composition {
    /// `owner_from`: the provider id of the module that is the source of persons (made first; it needs no module).
    /// `places`: the data folder of the module with this provider id.
    pub fn new(
        owner_from: impl Into<String>,
        places: impl Fn(&str) -> PathBuf + Send + 'static,
    ) -> Self {
        Self {
            owner_from: owner_from.into(),
            places: Box::new(places),
            actors: BTreeMap::new(),
            own: None,
            now: None,
            window: None,
        }
    }

    /// Who is at the door of the module `provider`: an object the root names PER DOOR, for a program of one person
    /// [`FixedActor`](crate::FixedActor)`(Actor::Person)`. It answers for the link of that module (its [`Hold`](crate::Hold))
    /// and for the seats the module makes for itself; the redeem-only link another module gets at this door is always a
    /// bot. A door the root does not name has bots only.
    ///
    /// SECURITY: all linked connections have the same caller, so the object cannot tell two holders of one link apart. A root
    /// therefore never gives a link it named a person (or a job of [`Hold::call`](crate::Hold::call)) to an AI front (MCP
    /// included) or to a run; until a bot or run has a linked connection of its own they stay on the socket.
    pub fn with_link_actor(
        mut self,
        provider: impl Into<String>,
        actor: impl ActorOfConnection + Send + Sync + 'static,
    ) -> Self {
        self.actors.insert(provider.into(), Arc::new(actor));
        self
    }

    /// Every linked connection (redeemers too) carries `user_id` as its caller id instead of the word `in-process`, so what
    /// is written is written by the same id as over a socket. The root passes it, usually
    /// [`own_user_id`](crate::own_user_id). Every module is handed it as its [`Start::self_caller`](super::Start::self_caller);
    /// without this call there is none. It makes nobody a person ([`with_link_actor`](Self::with_link_actor)).
    pub fn as_os_user(mut self, user_id: impl Into<String>) -> Self {
        self.own = Some(Caller::new(user_id, None));
        self
    }

    /// The caller of every linked connection: the user the root named, else the word `in-process`.
    pub(super) fn caller(&self) -> Caller {
        let own = self.own.clone();
        own.unwrap_or_else(|| Caller::new(IN_PROCESS, None))
    }

    /// The actor object of the door of `provider`.
    pub(super) fn actor_of(&self, provider: &str) -> Actors {
        let named = self.actors.get(provider).cloned();
        named.unwrap_or_else(|| Arc::new(AllBots))
    }

    /// What the HOST (the starter) attests about the connection of the program's WINDOW: the one connection of each
    /// [`Hold`](crate::Hold) ([`Hold::call`](crate::Hold::call) jobs), never a link between modules (redeem, read link). Only
    /// [`Attested::Program`] is accepted ([`hold_linked`](super::hold_linked) refuses another kind with `InvalidInput`):
    /// [`Attested::Module`] stays what the door stamps from a link it made. Without this call the window has no attestation.
    ///
    /// SECURITY: only the host hands one; the door never takes it from the wire.
    pub fn with_window_attested(mut self, attested: Attested) -> Self {
        self.window = Some(attested);
        self
    }

    /// The attestation of the window, checked: ONE place that refuses a kind the window may not carry.
    ///
    /// # Errors
    /// `InvalidInput`: the window was handed an attestation that is not a program.
    pub(super) fn window_stamp(&self) -> io::Result<Option<Attested>> {
        match &self.window {
            None => Ok(None),
            Some(program @ Attested::Program(_)) => Ok(Some(program.clone())),
            Some(_) => Err(refused(
                "the window may be attested as a program only".to_owned(),
            )),
        }
    }

    /// Another "now" than the clock of the system.
    pub fn with_clock(mut self, now: impl Fn() -> Utc + Send + Sync + 'static) -> Self {
        self.now = Some(Arc::new(now));
        self
    }
}

fn refused(why: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, why)
}

/// The provider ids in the order they are made: `first`, then every module after what it needs.
///
/// # Errors
/// `InvalidInput`: no maker for `first`, `first` needs a module, a need without a maker, or needs in a circle.
pub(super) fn order<'a>(
    makers: &'a Registry<dyn Maker>,
    first: &str,
) -> io::Result<Vec<&'a dyn Maker>> {
    let source = makers
        .get(first)
        .ok_or_else(|| refused(format!("no maker for the owner source {first}")))?;
    if !source.needs().is_empty() {
        return Err(refused(format!("the owner source {first} needs a module")));
    }
    let mut made = vec![source];
    let mut left: Vec<&dyn Maker> = makers.iter().filter(|m| m.key() != first).collect();
    while !left.is_empty() {
        let at = left
            .iter()
            .position(|m| {
                m.needs()
                    .iter()
                    .all(|need| made.iter().any(|done| done.key() == *need))
            })
            .ok_or_else(|| {
                let keys: Vec<&str> = left.iter().map(|m| m.key()).collect();
                refused(format!(
                    "needs that cannot be met (missing or in a circle): {}",
                    keys.join(", ")
                ))
            })?;
        made.push(left.remove(at));
    }
    Ok(made)
}
