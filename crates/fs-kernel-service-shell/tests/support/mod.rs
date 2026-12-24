//! A module that differs in nothing, and the sources of the owner.
//!
//! Pattern: Test double (Fake + Spy).
#![allow(
    dead_code,
    clippy::unused_async_trait_impl,
    clippy::unnecessary_literal_bound,
    clippy::result_large_err
)]

use fs_kernel_interfaces::module::kinds;
use std::cell::RefCell;
use std::io;
use std::path::PathBuf;

use fs_kernel_interfaces::module::{
    Applied, Blob, ChangeFeed, ChangePage, ChangesQuery, ClearedRevert, Context, Declaration,
    ModuleRead, Page, PageQuery, Refusal, RightsRules, StepRef,
};
use fs_kernel_interfaces::object::{Handlers, Registry};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_interfaces::owner::{LocalOwner, OwnerProblem};
use fs_kernel_rights::OwnerOnly;
use fs_kernel_service_shell::{ModuleName, ModuleService, ServiceStart};
use fs_kernel_types::{PersonRef, Utc};
use fs_rpc::ServerIdentity;
use fs_rpc::handled::Parts;

pub const ME: &str = "urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e01";

pub struct Note {
    rules: OwnerOnly,
    declared: Declaration,
    handlers: Handlers<()>,
}

impl Note {
    pub fn new(me: PersonRef) -> Self {
        Self {
            rules: OwnerOnly::new(me),
            declared: Declaration::of(Vec::new()).expect("nothing declared"),
            handlers: Registry::new(),
        }
    }
}

fn none<T>() -> Result<T, Refusal> {
    Err(Refusal::saying(&kinds::UNSUPPORTED, "not in this test"))
}

impl ModuleRead for Note {
    fn level(&self) -> u32 {
        2
    }
    fn provider(&self) -> &str {
        "note"
    }
    fn rules(&self) -> &dyn RightsRules {
        &self.rules
    }
    fn declared(&self) -> &Declaration {
        &self.declared
    }
    async fn page(&self, _: &Context, _: PageQuery) -> Result<Page, Refusal> {
        none()
    }
    async fn blob(&self, _: &Context, _: &str, _: &str) -> Result<Blob, Refusal> {
        none()
    }
    async fn changes(&self, _: &Context, _: ChangesQuery) -> Result<ChangePage, Refusal> {
        none()
    }
    fn feed(&self, _: ChangeFeed) {}
}

impl Parts for Note {
    type Unit = ();
    fn handlers(&self) -> &Handlers<()> {
        &self.handlers
    }
    fn unit(&self, _: &Context) {}
    async fn command_of(&self, _: &Context, _: &str) -> Result<Option<String>, Refusal> {
        Ok(None)
    }
    async fn revert(&self, _: ClearedRevert<'_>, _: StepRef, _: Utc) -> Result<Applied, Refusal> {
        none()
    }
}

/// What was asked of the start: `sample`, or the folder and the person `open` got.
#[derive(Default)]
pub struct Start(pub RefCell<Vec<Option<(PathBuf, PersonRef)>>>);

impl ModuleService for Start {
    fn module(&self) -> ModuleName {
        ModuleName::new("note")
    }
    fn identity(&self) -> ServerIdentity {
        ServerIdentity::new("fs-note-service", "0.0.0")
    }
}

impl ServiceStart for Start {
    type Parts = Note;
    fn sample(&self) -> io::Result<(Note, PersonRef)> {
        self.0.borrow_mut().push(None);
        Ok((Note::new(person(ME)), person(ME)))
    }
    async fn open(
        &self,
        data: &fs_kernel_trusted_path::PrivateDataDir,
        me: &PersonRef,
    ) -> io::Result<Note> {
        self.0
            .borrow_mut()
            .push(Some((data.path().to_owned(), me.clone())));
        Ok(Note::new(me.clone()))
    }
}

/// The person "me" is there.
pub struct Me;

impl LocalOwner for Me {
    fn owner(&self) -> Result<PersonRef, OwnerProblem> {
        Ok(person(ME))
    }
}

/// There is no person "me".
pub struct NoMe;

impl LocalOwner for NoMe {
    fn owner(&self) -> Result<PersonRef, OwnerProblem> {
        Err(OwnerProblem::NoMe {
            hint: "none yet".into(),
        })
    }
}
