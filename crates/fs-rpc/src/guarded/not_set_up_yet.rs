//! A service that waits for its owner: every connection gets the empty door until the module's own doors are handed over.
//!
//! Pattern: Decorator (`PerConnection`) + State (waiting -> ready). Extends: `PerConnection`.
//! Rights stay in the module's door: before the hand-over nothing reaches a module; after it every NEW connection is the
//! module's own `PerConnection` (its `Guarded` with its own rules). A connection made before is told `Disconnected`.
//!
//! Why it wraps the doors and not the rules: before "me" there is no module (its rules and its store are built FROM the
//! owner) and no person on a connection, and a rules `Deny` leaves as `forbidden` 403, never as the wanted 503.

use std::cell::RefCell;
use std::rc::Rc;

use capnp::capability::Client;
use capnp_rpc::new_client;
use fs_interfaces::owner::OwnerProblem;
use fs_types::ProviderName;

use super::empty_door::{EmptyDoor, Said};
use crate::transport::{Caller, CallerError, PerConnection};

/// Pattern: Value Object - whether the module's own doors are there. Not a bare `bool`: the caller reads a word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Readiness {
    /// Still waiting for the owner: every connection gets the empty door.
    Waiting,
    /// The module's own doors were handed over.
    Ready,
}

/// The two stages of the service, a closed set matched only in this file.
enum Stage<D> {
    Waiting(ProviderName),
    Ready(D),
}

/// What is said while nothing was heard from the owner source yet: fail closed, never "not set up".
const NOT_HEARD: &str = "the owner source has not answered yet";

/// Pattern: Decorator + State - a cheap handle (`Rc`); a clone is the same service. Build it inside the `LocalSet`.
pub struct NotSetUpYet<D: PerConnection> {
    stage: Rc<RefCell<Stage<D>>>,
    said: Rc<RefCell<Said>>,
}

impl<D: PerConnection> Clone for NotSetUpYet<D> {
    fn clone(&self) -> Self {
        Self {
            stage: self.stage.clone(),
            said: self.said.clone(),
        }
    }
}

impl<D: PerConnection> NotSetUpYet<D> {
    /// Waiting, with nothing heard yet: every call answers `unavailable` 503 `owner-unreachable` (fail closed) until the
    /// first answer of the owner source is told.
    #[must_use]
    pub fn new(provider: ProviderName) -> Self {
        let said = Said::Waiting(OwnerProblem::Unreachable {
            reason: NOT_HEARD.to_owned(),
        });
        Self {
            stage: Rc::new(RefCell::new(Stage::Waiting(provider))),
            said: Rc::new(RefCell::new(said)),
        }
    }

    /// Tell what the owner source answered last (while waiting). `NoMe` -> pages empty with the notice, everything else refused
    /// `not-set-up-yet`; any other problem -> everything refused `unavailable` (decided by `OwnerProblem`, not here).
    /// Live: the connections that exist already answer the new thing from their next call. Ignored after the hand-over.
    pub fn told(&self, problem: OwnerProblem) {
        if self.readiness() == Readiness::Waiting {
            *self.said.borrow_mut() = Said::Waiting(problem);
        }
    }

    /// Hand over to the module's own doors: every new connection gets `doors`, every earlier one `Disconnected`.
    /// A second call is ignored (the first doors stay; the shell never calls it twice).
    pub fn hand_over(&self, doors: D) {
        let mut stage = self.stage.borrow_mut();
        if matches!(*stage, Stage::Waiting(_)) {
            *stage = Stage::Ready(doors);
            *self.said.borrow_mut() = Said::Moved;
        }
    }

    /// Whether the doors were handed over (for the shell and the tests).
    #[must_use]
    pub fn readiness(&self) -> Readiness {
        match *self.stage.borrow() {
            Stage::Waiting(_) => Readiness::Waiting,
            Stage::Ready(_) => Readiness::Ready,
        }
    }
}

impl<D: PerConnection> PerConnection for NotSetUpYet<D> {
    fn bootstrap(&mut self, caller: &Caller) -> Client {
        match &mut *self.stage.borrow_mut() {
            Stage::Waiting(provider) => {
                let door = EmptyDoor::new(provider.clone(), self.said.clone());
                new_client::<fs_interfaces::formsource_capnp::form_source::Client, _>(door).client
            }
            Stage::Ready(doors) => doors.bootstrap(caller),
        }
    }

    fn refused(&mut self, why: &CallerError) {
        if let Stage::Ready(doors) = &mut *self.stage.borrow_mut() {
            doors.refused(why);
        }
    }
}
