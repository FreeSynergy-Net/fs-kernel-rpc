//! Who is on the other end of a connection: the caller, read from the system for EVERY connection.
//!
//! Pattern: Strategy ([`CallerSource`], one per system: `SO_PEERCRED` on Unix, the client process token of the named pipe on
//! Windows; a fake in the tests) + Factory per connection ([`PerConnection`]: the program builds its capability for each caller).
//! The caller is read from the system and from nothing else: never from a field the client sends, an argument or the
//! environment, not even for an administrator. A program that needs "who asks" takes it from the [`Caller`] its capability was
//! built with, so every call on that connection has the same, unforgeable answer. A bot is told apart by its key, later (edge).

use capnp::capability::Client;
use std::io;

use fs_kernel_way::{Caller, CallerError, CallerSource};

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
