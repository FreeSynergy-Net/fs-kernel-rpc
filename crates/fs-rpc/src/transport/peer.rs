//! Who is on the other end of a connection: the caller, read from the system for EVERY connection.
//!
//! Pattern: Strategy ([`CallerSource`], one per system: `SO_PEERCRED` on Unix, the client process token of the named pipe on
//! Windows; a fake in the tests) + Factory per connection ([`PerConnection`]: the program builds its capability for each caller).
//! The caller is read from the system and from nothing else: never from a field the client sends, an argument or the
//! environment, not even for an administrator. A program that needs "who asks" takes it from the [`Caller`] its capability was
//! built with, so every call on that connection has the same, unforgeable answer. A bot is told apart by its key, later (edge).

use std::fmt;
use std::io;

use capnp::capability::Client;
use fs_kernel_trusted_path::{ConnectedAt, ImagePath};

/// Who is on the other end: what the system says about the process that opened the connection.
/// The system's id of the user THIS process runs as, in the form of [`Caller::id`]: what a service compares a caller with to
/// know its own owner. `None` where the system does not say (then nobody is the owner: fail closed).
#[must_use]
pub fn own_user_id() -> Option<String> {
    #[cfg(unix)]
    {
        Some(rustix::process::geteuid().as_raw().to_string())
    }
    #[cfg(windows)]
    {
        fs_kernel_trusted_path::windows::sid::me()
            .ok()?
            .user
            .text()
            .ok()
    }
    #[cfg(not(any(unix, windows)))]
    {
        None
    }
}

/// Pattern: Value object - equal by what it holds (id, name, pid), no identity of its own, never changed after the transport made it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caller {
    id: String,
    name: Option<String>,
    pid: Option<u32>,
    connected_at: Option<ConnectedAt>,
    peer_image: Option<ImagePath>,
}

impl Caller {
    /// A caller by the system's id and, if the system knows it, name.
    #[must_use]
    pub fn new(id: impl Into<String>, name: Option<String>) -> Self {
        Self {
            id: id.into(),
            name,
            pid: None,
            connected_at: None,
            peer_image: None,
        }
    }

    /// The same caller with the process id the system measured on the connection. Only the transport of this crate calls
    /// it (not public): a caller, a program or a client cannot say its own pid.
    #[cfg(any(unix, windows))]
    #[must_use]
    pub(crate) fn with_pid(mut self, pid: Option<u32>) -> Self {
        self.pid = pid;
        self
    }

    /// The same caller with the moment the server accepted the connection (read from the clock right at the accept). Only the
    /// transport of this crate calls it (not public).
    #[cfg(windows)]
    #[must_use]
    pub(crate) fn with_connected_at(mut self, at: ConnectedAt) -> Self {
        self.connected_at = Some(at);
        self
    }

    /// The same caller with the program file of the peer, taken from the SAME proven process handle as the pid. Only the
    /// transport of this crate calls it (not public).
    #[cfg(windows)]
    #[must_use]
    pub(crate) fn with_peer_image(mut self, image: Option<ImagePath>) -> Self {
        self.peer_image = image;
        self
    }

    /// The moment the server accepted THIS connection, from the system clock; `None` where the transport does not read it (Unix:
    /// the kernel measures the peer at connect). A server that judges the process of the client passes it to
    /// `fs_kernel_trusted_path::windows::PeerProcess::of_client_to_judge_since`: a process that began after it is not the client.
    #[must_use]
    pub const fn connected_at(&self) -> Option<ConnectedAt> {
        self.connected_at
    }

    /// The program file of the peer, as the system reported it from the process handle that was PROVEN to be the peer at the
    /// accept (`PeerProcess`, bound by the accept moment, one `OpenProcess`); never what the peer says. Information proven at
    /// accept time: an identity NEVER grants, it only narrows (a server may refuse a peer whose image is not the one it expects,
    /// never admit one because of it).
    ///
    /// `None` where the transport proves no image (Unix) and when the peer was not proven (`PeerNotProven`) or the process could
    /// not be looked at: "unknown", so whoever decides by it must refuse (fail closed).
    #[must_use]
    pub const fn peer_image(&self) -> Option<&ImagePath> {
        self.peer_image.as_ref()
    }

    /// The system's id of the user: the decimal user id (`1000`) on Unix, the SID (`S-1-5-21-...`) on Windows.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The system's name of the user (`/etc/passwd` on Unix, the account name on Windows); `None` if the system has none.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The process id of the peer, as the operating system measured it on THIS connection (`SO_PEERCRED` on Unix); never
    /// what the peer says. Pattern: Value object - the pid is a fact of the connection, read once, never set from outside.
    /// On Windows it is the id of the named pipe client's process (`GetNamedPipeClientProcessId`); it is information only and
    /// never a way to find or end the process again (see `fs_kernel_trusted_path::windows::PeerProcess`).
    ///
    /// `None` where the system does not say it: when the process cannot be looked at on Windows, and when the kernel reports none or 0 (a peer in a pid namespace this process cannot see). `None` means "unknown", so whoever decides by the pid (the vault looks at the
    /// program on the other end) must refuse: fail closed. The pid is true at `connect`; a pid can be reused later.
    #[must_use]
    pub const fn pid(&self) -> Option<u32> {
        self.pid
    }
}

/// The system could not say who is on the other end. The connection is refused; the code is `caller-credentials`.
#[derive(Debug)]
#[non_exhaustive]
pub enum CallerError {
    /// The system refused to tell (`SO_PEERCRED`, the pipe client's process or token).
    Credentials(io::Error),
}

impl CallerError {
    /// The stable code.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Credentials(_) => "caller-credentials",
        }
    }
}

impl fmt::Display for CallerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Credentials(e) => write!(f, "{} ({:?})", self.code(), e.kind()),
        }
    }
}

impl std::error::Error for CallerError {}

/// Where the caller of one connection is read from. Implemented for the streams of the system; a test brings a fake.
pub trait CallerSource {
    /// Asks the system, now, for the caller of THIS connection.
    ///
    /// # Errors
    /// The system does not tell.
    fn caller(&self) -> Result<Caller, CallerError>;
}

/// The program's side: builds the capability handed to one connection, knowing who is on it.
pub trait PerConnection {
    /// The capability for this caller; it keeps the [`Caller`] and answers "who asks" from it on every call.
    fn bootstrap(&mut self, caller: &Caller) -> Client;

    /// A connection was dropped because the system did not tell who it is (nothing is served to it).
    fn refused(&mut self, _why: &CallerError) {}
}

/// Pattern: Adapter - one capability for everybody (the way [`serve`](crate::serve) works): the caller is not looked at.
pub struct Shared(
    /// The capability every connection gets.
    pub Client,
);

impl PerConnection for Shared {
    fn bootstrap(&mut self, _: &Caller) -> Client {
        self.0.clone()
    }
}

/// The capability for one new connection: the caller is asked for each connection anew, never kept from an earlier one.
///
/// The floor of "another user" is HERE, in the door, whatever the listener did (Advisor1 B2): a caller whose id is not the id of
/// the user this process runs as is dropped like one the system did not name ([`PerConnection::refused`]), so a listener that
/// hands over a foreign peer (a way crate with a mistake, a future way) cannot get it served. Where this process does not know
/// its own id (`own_user_id` is `None`) nobody is served: fail closed.
pub(crate) fn bootstrap_for<S: CallerSource + ?Sized, P: PerConnection>(
    stream: &S,
    per: &mut P,
) -> Option<Client> {
    match stream.caller() {
        Ok(caller) if own_user_id().as_deref() == Some(caller.id()) => Some(per.bootstrap(&caller)),
        Ok(_) => {
            per.refused(&CallerError::Credentials(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "the caller is another user",
            )));
            None
        }
        Err(why) => {
            per.refused(&why);
            None
        }
    }
}

/// The name of user `uid` in the text of a passwd file (`name:x:uid:gid:...`); the first entry wins, as in the system.
#[cfg(unix)]
#[must_use]
pub(crate) fn passwd_name(passwd: &str, uid: u32) -> Option<String> {
    let want = uid.to_string();
    passwd.lines().find_map(|line| {
        let mut f = line.split(':');
        let name = f.next()?;
        (f.nth(1)? == want && !name.is_empty() && !name.starts_with('#')).then(|| name.to_owned())
    })
}

#[cfg(test)]
#[path = "peer_tests.rs"]
mod tests;
