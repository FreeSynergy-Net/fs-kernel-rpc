//! The caller of a Unix connection. Pattern: Adapter (`SO_PEERCRED`, read again for every connection, to [`CallerSource`]).
//!
//! The kernel fills `SO_PEERCRED` with the effective user id the peer had when it connected (`geteuid` semantics, the same one
//! the Unix way compares against), not the real one. The pid is the one of the same call (`None` if the kernel gives none, or gives
//! 0: a peer in a pid namespace this process cannot see). The name comes from the system's passwd file by that id. Only this
//! crate builds a [`Caller`] from what the system measured: the way hands over a stream and gets the caller from here.

use tokio::net::UnixStream;

use crate::{Caller, CallerError, CallerSource};

/// The kernel's pid as a pid: negative is nonsense and 0 means "a peer in a pid namespace not visible here"; both are unknown.
fn peer_pid(raw: Option<i32>) -> Option<u32> {
    raw.filter(|&p| p > 0).and_then(|p| u32::try_from(p).ok())
}

/// The name of user `uid` in the text of a passwd file (`name:x:uid:gid:...`); the first entry wins, as in the system.
fn passwd_name(passwd: &str, uid: u32) -> Option<String> {
    let want = uid.to_string();
    passwd.lines().find_map(|line| {
        let mut f = line.split(':');
        let name = f.next()?;
        (f.nth(1)? == want && !name.is_empty() && !name.starts_with('#')).then(|| name.to_owned())
    })
}

/// The caller this process is: its effective user id, as the system says it (no passwd read: the id only).
#[must_use]
pub fn own_caller() -> Option<Caller> {
    Some(Caller::new(
        rustix::process::geteuid().as_raw().to_string(),
        None,
    ))
}

impl CallerSource for UnixStream {
    fn caller(&self) -> Result<Caller, CallerError> {
        let cred = self.peer_cred().map_err(CallerError::Credentials)?;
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
    use super::{CallerSource as _, passwd_name, peer_pid};
    use tokio::net::UnixStream;

    #[test]
    fn only_a_real_pid_is_a_pid() {
        assert_eq!(peer_pid(Some(4242)), Some(4242));
        assert_eq!(peer_pid(Some(0)), None);
        assert_eq!(peer_pid(Some(-1)), None);
        assert_eq!(peer_pid(None), None);
    }

    #[test]
    fn the_name_comes_from_the_entry_with_that_user_id_and_the_first_wins() {
        let passwd = "# c\nroot:x:0:0:r:/root:/bin/sh\nann:x:1000:1000::/h/ann:/bin/sh\nbob:x:1000:1000::/h/bob:/bin/sh\n:x:7:7:::\n";
        let name = |uid| passwd_name(passwd, uid);
        assert_eq!(name(0).as_deref(), Some("root"));
        assert_eq!(name(1000).as_deref(), Some("ann"));
        assert_eq!(name(7), None);
        assert_eq!(name(5), None);
        assert_eq!(passwd_name("", 0), None);
        // The user id is compared as a whole number: 100 is not 1000.
        assert_eq!(name(100), None);
    }

    /// A stream the kernel cannot give credentials for (a pipe, not a socket): the answer is the error, not a made-up user.
    #[test]
    fn a_real_stream_without_credentials_is_an_error_not_a_default_user() {
        let (reader, _writer) = std::io::pipe().unwrap();
        let std_stream = std::os::unix::net::UnixStream::from(std::os::fd::OwnedFd::from(reader));
        std_stream.set_nonblocking(true).unwrap();
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let _guard = rt.enter();
        let stream = UnixStream::from_std(std_stream).unwrap();
        let err = stream.caller().unwrap_err();
        assert_eq!(err.code(), "caller-credentials");
        // And a real socket pair says who we are: this user.
        let (a, _b) = UnixStream::pair().unwrap();
        let me = rustix::process::geteuid().as_raw().to_string();
        assert_eq!(a.caller().unwrap().id(), me);
        assert_eq!(a.caller().unwrap().pid(), Some(std::process::id()));
    }
}
