//! Connections of a run: the one profile `run`, listing the commands the test names.
//!
//! Pattern: Test double (a `Permits` with one profile) + Decorator (a `PerConnection` that makes every seat a run's).
#![allow(dead_code)]

use std::rc::Rc;

use fs_kernel_interfaces::module::{Actor, Refusal};
use fs_kernel_interfaces::object::{Budget, Frame, Permit, Permits, ProfileRef, Reply, SECONDS, STEPS};
use fs_kernel_way::{Caller};
use fs_rpc::{Ports, Run};
use fs_settings_rpc::person_of;

/// The profile `run` lists exactly these commands.
pub struct Listed(pub &'static [&'static str]);

impl Permits for Listed {
    fn permit<'a>(&'a self, profile: &'a ProfileRef) -> Reply<'a, Permit> {
        let found = (profile.name() == "run").then(|| {
            Permit::of(
                self.0.iter().copied(),
                Vec::new(),
                Budget::of([(STEPS, 1000), (SECONDS, 3600)]),
            )
            .expect("a permit")
        });
        Box::pin(std::future::ready(
            found.ok_or_else(|| Refusal::forbidden("unknown-profile")),
        ))
    }
}

/// A run under `run`, started by the person of `owner` (the program that makes the connection starts it, not the service).
pub fn started(owner: &Caller) -> Rc<Run> {
    let ports = Ports::new(|_: &Caller| Actor::Person, |c: &Caller| Some(person_of(c)));
    let by = ports.seat(owner, None).expect("the owner");
    futures::executor::block_on(ports.start_run(
        &by,
        ProfileRef::named("run").expect("a name"),
        Frame::new("test", "run"),
        fs_kernel_types::Utc::from_millis(0),
    ))
    .expect("started")
}

/// Every connection of `inner` is a seat of a run of the caller.
pub struct InRun(
    pub fs_settings_rpc::SettingsCallers<dyn fs_settings::SettingsStore, fs_settings::MemoryStore>,
);

impl fs_rpc::PerConnection for InRun {
    fn bootstrap(&mut self, caller: &Caller) -> capnp::capability::Client {
        let run = started(caller);
        self.0.connect_run(caller, &run)
    }
}
