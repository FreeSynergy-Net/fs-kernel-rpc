//! What the composition root of a linked program chooses, and the order the modules are made in.
//!
//! Pattern: Builder (the choices grow by appending) + a topological order over [`Maker::needs`].
//!
//! SECURITY: the defaults are closed. Without [`Composition::with_actor`] every connection is a bot; the owner of the device
//! comes from the one module the root names, and from nothing else.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use fs_interfaces::object::Registry;
use fs_types::Utc;

use super::Maker;
use crate::transport::Caller;
use crate::{ActorOfConnection, AllBots};

/// The word the system id of a linked connection says. No rule grants anything by it.
pub(super) const IN_PROCESS: &str = "in-process";

type Places = Box<dyn Fn(&str) -> PathBuf + Send>;
type Actor = Arc<dyn ActorOfConnection + Send + Sync>;
type Now = Arc<dyn Fn() -> Utc + Send + Sync>;

/// Pattern: Builder - the choices of the composition root for [`hold_linked`](super::hold_linked). `Send`: they travel to
/// the module thread.
#[must_use]
pub struct Composition {
    pub(super) owner_from: String,
    pub(super) places: Places,
    pub(super) actor: Actor,
    pub(super) caller: Caller,
    pub(super) now: Option<Now>,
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
            actor: Arc::new(AllBots),
            caller: caller(),
            now: None,
        }
    }

    /// Who on a connection is a person (a program of one person: [`OsUserIsPerson`](crate::OsUserIsPerson)).
    ///
    /// SECURITY: with `OsUserIsPerson` EVERY caller of EVERY linked handle is the person - all linked connections have the
    /// same caller, so the actor source cannot tell them apart. A root therefore never gives a linked handle (or a job of
    /// [`Hold::call`](crate::Hold::call)) to an AI front (MCP included) or to a run, until a bot or run has a linked
    /// connection of its own; until then they stay on the socket.
    pub fn with_actor(mut self, actor: impl ActorOfConnection + Send + Sync + 'static) -> Self {
        self.actor = Arc::new(actor);
        self
    }

    /// The program of ONE person, the one that runs it: every linked connection carries the id the system knows this
    /// process by (the user id; the SID on Windows) and counts as that person ([`OsUserIsPerson`](crate::OsUserIsPerson)), so
    /// what is written is written by the same id as over a socket. What [`with_actor`](Self::with_actor) says about who may
    /// get such a handle holds here too.
    ///
    /// # Errors
    /// The system does not say who runs this process (or has no such id).
    pub fn as_os_user(mut self) -> io::Result<Self> {
        self.caller = Caller::new(own_id()?, None);
        Ok(self.with_actor(crate::OsUserIsPerson))
    }

    /// Another "now" than the clock of the system.
    pub fn with_clock(mut self, now: impl Fn() -> Utc + Send + Sync + 'static) -> Self {
        self.now = Some(Arc::new(now));
        self
    }
}

#[cfg(unix)]
#[allow(clippy::unnecessary_wraps)] // the same call as on Windows
fn own_id() -> io::Result<String> {
    Ok(rustix::process::geteuid().as_raw().to_string())
}

#[cfg(windows)]
fn own_id() -> io::Result<String> {
    fs_trusted_path::windows::sid::my_sid_text()
}

#[cfg(not(any(unix, windows)))]
fn own_id() -> io::Result<String> {
    Err(io::ErrorKind::Unsupported.into())
}

/// The caller of every linked connection of a root that does not say who runs it ([`Composition::as_os_user`]).
fn caller() -> Caller {
    Caller::new(IN_PROCESS, None)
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
