//! Where a program listens and how it is reached: one implementation per system behind [`Endpoint`].
//! Pattern: Facade (declarations).

#[cfg(any(windows, test))]
mod admit;
#[cfg(any(windows, test))]
pub(crate) mod encode;
mod endpoint;
mod peer;
#[cfg(unix)]
mod peer_unix;
mod socket;
#[cfg(unix)]
mod unix;
#[cfg(unix)]
mod unix_dir;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(crate) use windows::beat;

#[cfg(any(windows, test))]
pub(crate) use admit::Owner;
pub(super) use endpoint::{Accepted, Endpoint};
pub(super) use peer::bootstrap_for;
pub use peer::{Caller, CallerError, CallerSource, PerConnection, Shared, own_user_id};
pub use socket::{BoundSocket, bind_socket, companion_path, default_socket};
#[cfg(unix)]
pub(super) use unix::Unix as System;
#[cfg(windows)]
pub(super) use windows::Windows as System;
