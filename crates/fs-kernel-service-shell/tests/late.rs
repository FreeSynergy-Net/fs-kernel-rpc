//! `serve_late` over a module of parts: the rows NS1 to NS11 of the kit, and what is the shell's own to prove.
//!
//! Pattern: Test (Fake module + the conformance kit).
#![allow(clippy::unused_async_trait_impl)] // the generated trait is async; the fake has nothing to await

mod support;

use std::io;
use std::process::ExitCode;

use fs_kernel_service_shell::kit::{ScriptedOwner, late_rows};
use fs_kernel_service_shell::{
    DataDir, ModuleName, ModuleService, ServiceStart, Words, serve_late,
};
use fs_rpc::ServerIdentity;
use fs_types::PersonRef;
use support::Note;

#[derive(Clone)]
struct LateNote;

impl ModuleService for LateNote {
    fn module(&self) -> ModuleName {
        ModuleName::new("note")
    }
    fn identity(&self) -> ServerIdentity {
        ServerIdentity::new("fs-note-service", "0.0.0")
    }
}

impl ServiceStart for LateNote {
    type Parts = Note;
    fn sample(&self) -> io::Result<(Note, PersonRef)> {
        Ok((Note::new(ScriptedOwner::me()), ScriptedOwner::me()))
    }
    async fn open(&self, _: &DataDir, me: &PersonRef) -> io::Result<Note> {
        Ok(Note::new(me.clone()))
    }
}

/// A module whose store does not open for "me".
#[derive(Clone)]
struct Broken;

impl ModuleService for Broken {
    fn module(&self) -> ModuleName {
        ModuleName::new("broken")
    }
    fn identity(&self) -> ServerIdentity {
        ServerIdentity::new("fs-broken-service", "0.0.0")
    }
}

impl ServiceStart for Broken {
    type Parts = Note;
    fn sample(&self) -> io::Result<(Note, PersonRef)> {
        Err(io::Error::other("no sample"))
    }
    async fn open(&self, _: &DataDir, _: &PersonRef) -> io::Result<Note> {
        Err(io::Error::other("the store does not open"))
    }
}

#[test]
fn every_row_of_the_kit_holds_for_a_module_of_parts() {
    late_rows(LateNote);
}

/// The log of a service, readable after it ended.
#[derive(Clone, Default)]
struct Log(std::sync::Arc<std::sync::Mutex<String>>);

impl io::Write for Log {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0
            .lock()
            .unwrap()
            .push_str(&String::from_utf8_lossy(bytes));
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn words(dir: &std::path::Path) -> Words {
    [
        "--socket".into(),
        dir.join("s").into_os_string(),
        "--data".into(),
        dir.join("data").into_os_string(),
    ]
    .into_iter()
    .collect()
}

#[test]
fn a_store_that_fails_to_open_after_me_ends_the_service_with_one_line_and_exit_1() {
    let dir = tempfile::tempdir().unwrap();
    let log = Log::default();
    let code = serve_late(
        Broken,
        words(dir.path()),
        ScriptedOwner::me_after(0),
        log.clone(),
    );
    assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::FAILURE));
    let said = log.0.lock().unwrap().clone();
    assert_eq!(said.lines().count(), 1, "{said}");
    assert!(
        said.contains("fs-broken-service") && said.contains("the store does not open"),
        "{said}"
    );
}

#[test]
fn a_bad_word_is_a_mistake_and_the_source_is_never_asked() {
    let dir = tempfile::tempdir().unwrap();
    let owner = ScriptedOwner::me_after(0);
    let words: Words = ["--actor", "x"].into_iter().collect();
    let log = Log::default();
    let code = serve_late(LateNote, words, owner.clone(), log.clone());
    assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::from(2)));
    assert_eq!(owner.asked().times(), 0);
    assert!(!dir.path().join("data").exists());
}

#[test]
fn a_bad_data_folder_fails_the_start_at_once_before_anybody_is_asked() {
    let dir = tempfile::tempdir().unwrap();
    let blocker = dir.path().join("file");
    std::fs::write(&blocker, "x").unwrap();
    let words: Words = [
        "--socket".into(),
        dir.path().join("s").into_os_string(),
        "--data".into(),
        blocker.join("inside").into_os_string(),
    ]
    .into_iter()
    .collect();
    let owner = ScriptedOwner::me_after(0);
    let log = Log::default();
    let code = serve_late(LateNote, words, owner.clone(), log.clone());
    assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::FAILURE));
    assert_eq!(owner.asked().times(), 0);
}

#[test]
fn every_module_name_of_letters_is_a_provider_name() {
    for name in ["a", "note", "catalog", "group", "a-b-c1", "x9"] {
        // `ModuleName::new` is a const check; the default hook turns the name into the provider.
        struct Named(ModuleName);
        impl ModuleService for Named {
            fn module(&self) -> ModuleName {
                self.0
            }
            fn identity(&self) -> ServerIdentity {
                ServerIdentity::new("fs-x-service", "0.0.0")
            }
        }
        let leaked: &'static str = Box::leak(name.to_owned().into_boxed_str());
        let provider = Named(ModuleName::new(leaked)).provider();
        assert_eq!(
            fs_types::contract_name::CheckedName::as_str(&provider),
            name
        );
    }
}
