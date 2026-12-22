//! The three traits of a way.
//!
//! Pattern: Strategy (one object per kind of link; the composition root hands one to the door, never a `cfg` alias) + Null Object
//! ([`NullWay`](super::NullWay)). Object safe on purpose: the connections are local, so boxing costs nothing next to the
//! system call, and a root can hold two ways at once.

use std::io;

use fs_kernel_types::ProviderName;
use futures::future::LocalBoxFuture;
use tokio::io::{AsyncRead, AsyncWrite};

use crate::address::WayAddress;
use crate::caller::{Caller, CallerError, CallerSource};

/// What a [`Listener`] found when it looked at the next caller.
pub enum Arrival<L> {
    /// A caller that is this user: serve it.
    Peer(L),
    /// A caller that is somebody else, or that gave up: dropped.
    Skip,
    /// The system is out of descriptors or memory for now: wait a little, then ask again.
    Pause,
}

/// Pattern: Strategy - one way of being reached (a kind of link): where, how to listen, how to connect.
pub trait Way {
    /// Where a server of `program` listens when nobody says otherwise. `None`: this way has no such place here (the person
    /// names one).
    fn address(&self, program: &ProviderName) -> Option<WayAddress>;

    /// Listens at `at`, so that a second start never touches the data of the first.
    ///
    /// # Errors
    /// The place is taken, not allowed, or this way has no listener (`Unsupported`).
    fn listen(&self, at: &WayAddress) -> LocalBoxFuture<'_, io::Result<Box<dyn Listener>>>;

    /// Reaches the server at `at`; refuses one that another user runs (`PermissionDenied`).
    ///
    /// # Errors
    /// Nothing listens there, the server is another user's, or this way cannot connect (`Unsupported`).
    fn connect(&self, at: &WayAddress) -> LocalBoxFuture<'_, io::Result<Box<dyn Link>>>;
}

/// Pattern: Iterator - the server end of a way: it hands out the next arrival, one at a time.
pub trait Listener {
    /// Waits for the next caller.
    ///
    /// # Errors
    /// The listener failed in a way that will not pass.
    fn accept(&self) -> LocalBoxFuture<'_, io::Result<Arrival<Box<dyn Link>>>>;
}

/// Pattern: Adapter - one open connection of either end (a byte stream) that also says who is on it.
pub trait Link: AsyncRead + AsyncWrite + Unpin {
    /// Asks the system, now, for the caller of THIS connection. The door drops a link whose caller it cannot read: never an
    /// anonymous or "unknown" caller (fail closed).
    ///
    /// # Errors
    /// The system does not tell.
    fn caller(&self) -> Result<Caller, CallerError>;
}

/// Every stream the system makes and that can say its caller (`SO_PEERCRED`, the pipe client's token) is a link.
impl<S: CallerSource + AsyncRead + AsyncWrite + Unpin> Link for S {
    fn caller(&self) -> Result<Caller, CallerError> {
        CallerSource::caller(self)
    }
}

/// A link as an object says who is on it as the link does, so the door's one function for a new connection takes either.
impl CallerSource for dyn Link + '_ {
    fn caller(&self) -> Result<Caller, CallerError> {
        Link::caller(self)
    }
}
