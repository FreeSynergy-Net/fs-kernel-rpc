//! Who may be served: a caller is admitted only if the system itself says it runs as THIS user; anything else, and any caller the
//! system does not describe, is refused.
//!
//! Pattern: Specification (is this caller the owner?) over the Strategy [`CallerSource`] (one source per system: the client token of
//! the named pipe on Windows, `SO_PEERCRED` on Unix, a fake in the tests). The decision never looks at a field the client sends and
//! never falls back to "whoever could open the connection": if the system cannot say who it is, nobody is served (fail closed).
//! Windows hands its connections through here; Unix keeps its own check (`is_me`) and is not changed by this file.

#[cfg(windows)]
use super::peer::own_user_id;
use super::peer::{Caller, CallerError, CallerSource};

/// The user the server runs as, in the system's own id (the SID on Windows, the decimal user id on Unix). Pattern: Value object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Owner(String);

impl Owner {
    /// The owner by the system's id.
    #[cfg(test)]
    pub(crate) fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// The user of this process; `None` where the system does not say (then nobody can be admitted).
    #[cfg(windows)]
    pub(crate) fn of_this_process() -> Option<Self> {
        own_user_id().map(Self)
    }

    /// The id as text, for the one place that builds a name from it.
    pub(crate) fn id(&self) -> &str {
        &self.0
    }
}

/// Why a caller was not served. The reason is for whoever logs it (and for the tests); the transport only drops the caller.
#[derive(Debug)]
#[allow(dead_code)] // the fields are read through `Debug` and by the tests
pub(crate) enum Refusal {
    /// The system says it is somebody else.
    OtherUser,
    /// The system would not say (fail closed).
    Unknown(CallerError),
}

/// Ask the system, now, who is on `source`, and admit it only if it is `owner`.
pub(crate) fn admit(source: &impl CallerSource, owner: &Owner) -> Result<Caller, Refusal> {
    match source.caller() {
        Ok(caller) if caller.id() == owner.id() => Ok(caller),
        Ok(_) => Err(Refusal::OtherUser),
        Err(why) => Err(Refusal::Unknown(why)),
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::{Owner, Refusal, admit};
    use crate::transport::{Caller, CallerError, CallerSource};

    struct Says(Result<Caller, io::ErrorKind>);

    impl CallerSource for Says {
        fn caller(&self) -> Result<Caller, CallerError> {
            self.0
                .clone()
                .map_err(|k| CallerError::Credentials(io::Error::from(k)))
        }
    }

    fn user(id: &str) -> Says {
        Says(Ok(Caller::new(id, None)))
    }

    #[test]
    fn the_owner_is_served_and_the_caller_is_what_the_system_said() {
        let c = admit(&user("S-1-5-21-1"), &Owner::new("S-1-5-21-1"))
            .expect("the owner must be served");
        assert_eq!(c.id(), "S-1-5-21-1");
    }

    #[test]
    fn another_user_is_refused_even_with_a_similar_id() {
        for other in ["S-1-5-21-2", "S-1-5-21-10", "S-1-5-21-1 ", "s-1-5-21-1", ""] {
            assert!(
                matches!(
                    admit(&user(other), &Owner::new("S-1-5-21-1")),
                    Err(Refusal::OtherUser)
                ),
                "{other:?}"
            );
        }
    }

    #[test]
    fn a_caller_the_system_does_not_describe_is_refused_not_served_as_somebody() {
        let none = Says(Err(io::ErrorKind::PermissionDenied));
        assert!(matches!(
            admit(&none, &Owner::new("S-1-5-21-1")),
            Err(Refusal::Unknown(_))
        ));
    }
}
