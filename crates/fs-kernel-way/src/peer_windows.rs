//! The caller of a Windows pipe connection. Pattern: Adapter (the token of the pipe client's process, the server process's token,
//! read again for every connection, into a [`Caller`]).
//!
//! Only this crate builds a [`Caller`] from what the system measured (the pid, the accept moment, the program file of the peer):
//! the way crate hands over the pipe and the accept moment and gets the caller from here, never setting a fact of its own.

use fs_kernel_trusted_path::ConnectedAt;
use fs_kernel_trusted_path::windows::{PeerProcess, sid};
use tokio::net::windows::named_pipe::{NamedPipeClient, NamedPipeServer};

use crate::{Caller, CallerError};

/// The caller of the SERVER end of a connection, that is the client on the pipe `pipe`: its user (token), and the pid and the
/// program file of the process proven against the ACCEPT moment `connected_at` (one `OpenProcess`: never a second look at the
/// number). The pid and the image are `None` if the process cannot be proven.
///
/// # Errors
/// The system does not tell who the client is (fail closed).
pub fn caller_of_client(
    pipe: &NamedPipeServer,
    connected_at: ConnectedAt,
) -> Result<Caller, CallerError> {
    let (id, name) = sid::client_caller(pipe).map_err(CallerError::Credentials)?;
    // Information only (a log line, a message): the pid is read from the same pipe, proven against the ACCEPT moment.
    let peer = PeerProcess::of_client_to_judge_since(pipe, connected_at).ok();
    let pid = peer.as_ref().map(|peer| peer.pid().number());
    let image = peer.as_ref().map(|peer| peer.image().clone());
    Ok(Caller::new(id, name)
        .with_pid(pid)
        .with_peer_image(image)
        .with_connected_at(connected_at))
}

/// The caller of the CLIENT end of a connection: the user of the SERVER process of the pipe (`GetNamedPipeServerProcessId`, then
/// the token of that process).
///
/// # Errors
/// The system does not tell who the server is (fail closed).
pub fn caller_of_server(pipe: &NamedPipeClient) -> Result<Caller, CallerError> {
    let (id, name) = sid::server_caller(pipe).map_err(CallerError::Credentials)?;
    Ok(Caller::new(id, name))
}

/// The caller this process is: its user (the SID of its token), as the system says it.
#[must_use]
pub fn own_caller() -> Option<Caller> {
    let id = fs_kernel_trusted_path::windows::sid::me()
        .ok()?
        .user
        .text()
        .ok()?;
    Some(Caller::new(id, None))
}
