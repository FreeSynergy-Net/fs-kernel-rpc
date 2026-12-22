//! The caller of a Unix connection. Pattern: Adapter (`SO_PEERCRED`, read again for every connection, to [`CallerSource`]).
//!
//! The kernel fills `SO_PEERCRED` with the effective user id the peer had when it connected (`geteuid` semantics, the same one
//! [`is_me`](super::unix) compares against), not the real one. The pid is the one of the same call (`None` if the kernel gives none, or gives 0: a peer in a pid namespace this process cannot see). The name comes from the system's passwd file by that id.

use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::UnixStream;

use fs_kernel_way::{Caller, CallerError, CallerSource};

use super::peer::passwd_name;

/// The kernel's pid as a pid: negative is nonsense and 0 means "a peer in a pid namespace not visible here"; both are unknown.
fn peer_pid(raw: Option<i32>) -> Option<u32> {
    raw.filter(|&p| p > 0).and_then(|p| u32::try_from(p).ok())
}

/// A Unix socket connection of either end, as a [`Link`](fs_kernel_way::Link): the stream and who is on the other end of it. The stream
/// type is tokio's, so the caller port needs this local type (a foreign trait cannot be implemented for a foreign type); #7 moves it
/// with the way into fs-os-unix.
///
/// Pattern: Adapter - a `UnixStream` that names its caller from `SO_PEERCRED`.
#[derive(Debug)]
pub struct UnixPeer(pub(super) UnixStream);

impl AsyncRead for UnixPeer {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_read(cx, buf)
    }
}

impl AsyncWrite for UnixPeer {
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
    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.0).poll_write_vectored(cx, bufs)
    }
    fn is_write_vectored(&self) -> bool {
        self.0.is_write_vectored()
    }
}

impl CallerSource for UnixPeer {
    fn caller(&self) -> Result<Caller, CallerError> {
        let cred = self.0.peer_cred().map_err(CallerError::Credentials)?;
        let uid = cred.uid();
        let pid = peer_pid(cred.pid());
        let name = std::fs::read_to_string("/etc/passwd")
            .ok()
            .and_then(|text| passwd_name(&text, uid));
        Ok(Caller::new(uid.to_string(), name).with_pid(pid))
    }
}

#[cfg(test)]
mod tests {
    use super::peer_pid;

    #[test]
    fn only_a_real_pid_is_a_pid() {
        assert_eq!(peer_pid(Some(4242)), Some(4242));
        assert_eq!(peer_pid(Some(0)), None);
        assert_eq!(peer_pid(Some(-1)), None);
        assert_eq!(peer_pid(None), None);
    }
}
