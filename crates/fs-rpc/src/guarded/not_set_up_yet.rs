//! A service that waits for its owner: every connection gets the empty door until the module's own doors are handed over.
//!
//! Pattern: Decorator (`PerConnection`) + State (waiting -> ready). Extends: `PerConnection`.
//! Rights stay in the module's door: before the hand-over nothing reaches a module, a store or a rule; after it every NEW
//! connection is the module's own `PerConnection` (its `Guarded` with its own rules). A connection made before is told
//! "connect again" (`Disconnected`). Fail closed: until the owner source has been heard, everything is refused `unavailable`.

use std::cell::RefCell;
use std::rc::Rc;

use capnp::capability::Client;
use capnp_rpc::new_client;
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::owner::OwnerProblem;
use fs_kernel_types::ProviderName;

use super::empty_door::EmptyDoor;
use crate::transport::PerConnection;
use fs_kernel_way::{Caller, CallerError};

/// Pattern: Value Object - whether the module's own doors answer yet (no bare `bool`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Readiness {
    /// The empty door answers.
    Waiting,
    /// The module's own doors answer every new connection.
    Ready,
}

/// The two stages, matched only in this file.
enum Stage<D> {
    Waiting,
    Ready(D),
}

/// Pattern: Decorator + State - a cheap handle (`Rc`); a clone is the same service. Build it inside the `LocalSet`.
///
/// Nothing here waits: [`told`](Self::told) and [`hand_over`](Self::hand_over) are called on the `LocalSet` by whoever asks the
/// owner source (the shell's watch task).
pub struct NotSetUpYet<D: PerConnection> {
    stage: Rc<RefCell<Stage<D>>>,
    door: EmptyDoor,
}

impl<D: PerConnection> Clone for NotSetUpYet<D> {
    fn clone(&self) -> Self {
        Self {
            stage: self.stage.clone(),
            door: self.door.clone(),
        }
    }
}

impl<D: PerConnection> NotSetUpYet<D> {
    /// Waiting, with nothing heard yet: every call answers `unavailable` 503 `owner-unreachable` (fail closed) until the first
    /// answer of the owner source is told. `provider` is what `hello` says before the module exists.
    #[must_use]
    pub fn new(provider: ProviderName) -> Self {
        Self {
            stage: Rc::new(RefCell::new(Stage::Waiting)),
            door: EmptyDoor::new(provider),
        }
    }

    /// Tell what the owner source answered last (while waiting): `NoMe` gives pages empty with the notice and every other call
    /// refused `not-set-up-yet`; any other problem refuses everything `unavailable` (`OwnerProblem` decides, not this type).
    /// After the hand-over it changes nothing.
    pub fn told(&self, problem: OwnerProblem) {
        if self.readiness() == Readiness::Waiting {
            self.door.told(problem);
        }
    }

    /// Hand over to the module's own doors: every new connection gets `doors`, every earlier one "connect again". A second call is
    /// ignored (the first doors stay).
    pub fn hand_over(&self, doors: D) {
        let mut stage = self.stage.borrow_mut();
        if matches!(*stage, Stage::Waiting) {
            *stage = Stage::Ready(doors);
            self.door.moved();
        }
    }

    /// Whether the doors were handed over.
    #[must_use]
    pub fn readiness(&self) -> Readiness {
        match &*self.stage.borrow() {
            Stage::Waiting => Readiness::Waiting,
            Stage::Ready(_) => Readiness::Ready,
        }
    }
}

impl<D: PerConnection> PerConnection for NotSetUpYet<D> {
    fn bootstrap(&mut self, caller: &Caller) -> Client {
        match &mut *self.stage.borrow_mut() {
            Stage::Waiting => new_client::<form_source::Client, _>(self.door.clone()).client,
            Stage::Ready(doors) => doors.bootstrap(caller),
        }
    }

    fn refused(&mut self, why: &CallerError) {
        if let Stage::Ready(doors) = &mut *self.stage.borrow_mut() {
            doors.refused(why);
        }
    }
}
