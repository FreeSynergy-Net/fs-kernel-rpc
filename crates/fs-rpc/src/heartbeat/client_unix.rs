//! The wire of the heartbeat client on Unix: the socket `<socket>.beat`, the process behind it looked at with `SO_PEERCRED`.
//!
//! Pattern: Strategy (the wire of the heartbeat client on Unix).

use super::place::beat_place;
use crate::way::Reach;
use std::io;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

fn timed_out() -> io::Error {
    io::Error::new(io::ErrorKind::TimedOut, "the heartbeat did not answer")
}

/// A check of the process behind the heartbeat socket: `true` if it runs as this user.
pub(super) type Admit = fn(&UnixStream) -> bool;

/// The client's check of its server: the user of the process that listens is this user.
fn server_is_me(stream: &UnixStream) -> bool {
    stream
        .peer_cred()
        .is_ok_and(|c| c.uid() == rustix::process::geteuid().as_raw())
}

/// Send `line`, read the one line that answers; every step within `limit`.
pub(super) async fn exchange(
    socket: &Reach,
    line: &str,
    limit: Duration,
    expect_pid: Option<i32>,
) -> io::Result<String> {
    exchange_with(socket, line, limit, expect_pid, server_is_me).await
}

/// [`exchange`] with the check of the server as an argument (the test of the refusal gives a check that says no).
pub(super) async fn exchange_with(
    socket: &Reach,
    line: &str,
    limit: Duration,
    expect_pid: Option<i32>,
    admit: Admit,
) -> io::Result<String> {
    let work = async {
        let stream = UnixStream::connect(beat_place(socket)?.text()).await?;
        let cred = stream.peer_cred()?;
        if let Some(pid) = expect_pid
            && cred.pid() != Some(pid)
        {
            // A heartbeat of another process (or a leftover file) is no channel of this server.
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "the heartbeat belongs to another process",
            ));
        }
        if !admit(&stream) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "served by another user",
            ));
        }
        let (r, mut w) = stream.into_split();
        w.write_all(format!("{line}\n").as_bytes()).await?;
        let mut answer = String::new();
        BufReader::new(r.take(256)).read_line(&mut answer).await?;
        if answer.is_empty() {
            // The server hung up without a line (a client that is not believed is dropped so): no answer.
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "the heartbeat hung up without an answer",
            ));
        }
        Ok(answer.trim().to_owned())
    };
    tokio::time::timeout(limit, work)
        .await
        .map_err(|_| timed_out())?
}
