//! The caller of a Unix connection. Pattern: Adapter (`SO_PEERCRED`, read again for every connection, to [`CallerSource`]).
//!
//! The kernel fills `SO_PEERCRED` with the effective user id the peer had when it connected (`geteuid` semantics, the same one
//! [`is_me`](super::unix) compares against), not the real one. The pid is the one of the same call (`None` if the kernel gives none, or gives 0: a peer in a pid namespace this process cannot see). The name comes from the system's passwd file by that id.

use tokio::net::UnixStream;

use super::peer::{Caller, CallerError, CallerSource, passwd_name};

/// The kernel's pid as a pid: negative is nonsense and 0 means "a peer in a pid namespace not visible here"; both are unknown.
fn peer_pid(raw: Option<i32>) -> Option<u32> {
    raw.filter(|&p| p > 0).and_then(|p| u32::try_from(p).ok())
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
    use super::peer_pid;

    #[test]
    fn only_a_real_pid_is_a_pid() {
        assert_eq!(peer_pid(Some(4242)), Some(4242));
        assert_eq!(peer_pid(Some(0)), None);
        assert_eq!(peer_pid(Some(-1)), None);
        assert_eq!(peer_pid(None), None);
    }
}
