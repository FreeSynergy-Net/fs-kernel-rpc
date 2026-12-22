//! One accepted connection of the pipe server: the pipe instance plus the MOMENT it was accepted.
//!
//! Pattern: Decorator - the stream behaves exactly like the pipe instance it wraps (read, write, raw handle) and carries one
//! more fact of the connection, read from the system clock right at the accept: [`ConnectedAt`]. The [`Caller`](super::Caller)
//! of the connection carries it on, so a server that judges the client (the vault) can say "a process that began after the
//! accept is not my client".

use std::io;
use std::os::windows::io::{AsRawHandle, RawHandle};
use std::pin::Pin;
use std::task::{Context, Poll};

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::windows::named_pipe::{NamedPipeClient, NamedPipeServer};

use fs_kernel_trusted_path::ConnectedAt;
use fs_kernel_trusted_path::windows::{PeerProcess, sid};

use super::super::peer::{Caller, CallerError, CallerSource};

/// The server end of one accepted connection.
#[derive(Debug)]
pub struct ServedPipe {
    pipe: NamedPipeServer,
    connected_at: ConnectedAt,
}

impl ServedPipe {
    /// The instance that was just connected; `connected_at` was read right at the accept.
    pub(super) fn new(pipe: NamedPipeServer, connected_at: ConnectedAt) -> Self {
        Self { pipe, connected_at }
    }

    /// The same connection judged against another accept moment (tests: a moment before the peer began).
    #[cfg(test)]
    pub(super) fn accepted_at(mut self, at: ConnectedAt) -> Self {
        self.connected_at = at;
        self
    }

    /// When the connection was accepted.
    #[must_use]
    pub fn connected_at(&self) -> ConnectedAt {
        self.connected_at
    }
}

impl AsRawHandle for ServedPipe {
    fn as_raw_handle(&self) -> RawHandle {
        self.pipe.as_raw_handle()
    }
}

impl AsyncRead for ServedPipe {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.pipe).poll_read(cx, buf)
    }
}

impl AsyncWrite for ServedPipe {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.pipe).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.pipe).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.pipe).poll_shutdown(cx)
    }
}

impl CallerSource for ServedPipe {
    fn caller(&self) -> Result<Caller, CallerError> {
        let (id, name) = sid::client_caller(&self.pipe).map_err(CallerError::Credentials)?;
        // Information only (a log line, a message): the pid is read from the same pipe, proven against the ACCEPT moment, and
        // `None` if it cannot be.
        // The image comes from the SAME proven handle (one `OpenProcess`): never from a second look at the number.
        let peer = PeerProcess::of_client_to_judge_since(&self.pipe, self.connected_at).ok();
        let pid = peer.as_ref().map(|peer| peer.pid().number());
        let image = peer.as_ref().map(|peer| peer.image().clone());
        Ok(Caller::new(id, name)
            .with_pid(pid)
            .with_peer_image(image)
            .with_connected_at(self.connected_at))
    }
}

/// The client end of a connection: the pipe the program opened, whose OTHER end is the server.
///
/// Pattern: Decorator - behaves like the pipe it wraps (read, write, raw handle) and says who is on the other end, so it is a
/// [`Link`](crate::Link) like the accepted end: the caller it names is the SERVER process's user (`GetNamedPipeServerProcessId`,
/// then the token of that process), asked again for every call and failing closed when the system does not tell.
#[derive(Debug)]
pub struct ServerPipe(pub(super) NamedPipeClient);

impl AsRawHandle for ServerPipe {
    fn as_raw_handle(&self) -> RawHandle {
        self.0.as_raw_handle()
    }
}

impl AsyncRead for ServerPipe {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_read(cx, buf)
    }
}

impl AsyncWrite for ServerPipe {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.0).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_shutdown(cx)
    }
}

impl CallerSource for ServerPipe {
    fn caller(&self) -> Result<Caller, CallerError> {
        let (id, name) = sid::server_caller(&self.0).map_err(CallerError::Credentials)?;
        Ok(Caller::new(id, name))
    }
}
