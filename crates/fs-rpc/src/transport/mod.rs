//! Where a program listens and how it is reached: one implementation per system behind [`Endpoint`].
//! Pattern: Facade (declarations).

mod endpoint;
mod peer;
#[cfg(unix)]
mod peer_unix;
mod socket;
#[cfg(unix)]
mod unix;
#[cfg(unix)]
mod unix_dir;
#[cfg(unix)]
mod unix_way;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(crate) use windows::{beat, end_server_holding};

pub(super) use endpoint::Endpoint;
pub(super) use peer::bootstrap_for;
pub use peer::{Caller, CallerError, CallerSource, PerConnection, Shared, own_user_id};
pub use socket::{BoundSocket, bind_socket, companion_path, default_socket};
#[cfg(unix)]
pub(super) use unix::Unix as System;
#[cfg(unix)]
pub(super) use unix_way::UnixWay as SystemWay;
#[cfg(windows)]
pub(super) use windows::{Windows as System, WindowsWay as SystemWay};
