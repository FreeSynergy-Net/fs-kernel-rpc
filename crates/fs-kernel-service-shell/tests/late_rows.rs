//! `serve_late`: the rows NS1-NS11 of the kit against a small module, and the two ends the kit does not show (a module that
//! does not open for the "me" it found; a module name as a provider).
#![cfg(feature = "kit")]
#![allow(clippy::unused_async_trait_impl)] // the trait method is async; these doubles have nothing to await

mod support;

use std::io::{self, Write};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_service_shell::kit::{OwnHello, late_rows};
use fs_kernel_service_shell::{ModuleName, ModuleService, ServiceStart, Words, serve_late};
use fs_kernel_types::PersonRef;
use fs_rpc::ServerIdentity;
use support::{ME, Me, Note};

/// A module of parts that opens for its "me" (a unit struct: it can be sent to the thread of the service).
#[derive(Clone)]
struct Late;

impl ModuleService for Late {
    fn module(&self) -> ModuleName {
        ModuleName::new("note")
    }
    fn identity(&self) -> ServerIdentity {
        ServerIdentity::new("fs-note-service", "0.0.0")
    }
}

impl ServiceStart for Late {
    type Parts = Note;
    fn sample(&self) -> io::Result<(Note, PersonRef)> {
        Ok((Note::new(person(ME)), person(ME)))
    }
    async fn open(
        &self,
        _: &fs_kernel_trusted_path::PrivateDataDir,
        me: &PersonRef,
    ) -> io::Result<Note> {
        Ok(Note::new(me.clone()))
    }
}

#[test]
fn the_kit_rows_hold_for_a_module_of_parts() {
    // `note.create` is not declared by the test module: an undeclared command is refused the same way before "me".
    let own = OwnHello {
        level: 2,
        provider: "note",
    };
    late_rows(Late, &["notes@1.0.0"], &["note.create"], own);
}

/// A module whose store does not open.
struct Broken;

impl ModuleService for Broken {
    fn module(&self) -> ModuleName {
        ModuleName::new("note")
    }
    fn identity(&self) -> ServerIdentity {
        ServerIdentity::new("fs-note-service", "0.0.0")
    }
}

impl ServiceStart for Broken {
    type Parts = Note;
    fn sample(&self) -> io::Result<(Note, PersonRef)> {
        Err(io::Error::other("no sample"))
    }
    async fn open(
        &self,
        _: &fs_kernel_trusted_path::PrivateDataDir,
        _: &PersonRef,
    ) -> io::Result<Note> {
        Err(io::Error::other("the store does not open"))
    }
}

struct Sink(Arc<Mutex<Vec<u8>>>);

impl Write for Sink {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_store_that_does_not_open_after_me_ends_the_service_with_one_line_and_failure() {
    let dir = tempfile::tempdir().unwrap();
    let words: Words = [
        "--socket".into(),
        dir.path().join("s").into_os_string(),
        "--data".into(),
        dir.path().join("data").into_os_string(),
    ]
    .into_iter()
    .collect();
    let log = Arc::new(Mutex::new(Vec::new()));
    let got = serve_late(Broken, words, Me, Sink(log.clone()));
    assert_eq!(format!("{got:?}"), format!("{:?}", ExitCode::FAILURE));
    let said = String::from_utf8(log.lock().unwrap().clone()).unwrap();
    assert_eq!(said.lines().count(), 1, "{said}");
    assert!(said.contains("the store does not open"), "{said}");
}

#[test]
fn every_module_name_is_a_provider_name() {
    use fs_kernel_types::contract_name::CheckedName;
    // A name that starts with a digit is not a provider name by itself: it gets `module-` in front, so the answer always is one.
    for (name, provider) in [("note", "note"), ("2fa", "module-2fa"), ("a-b-9", "a-b-9")] {
        struct Named(ModuleName);
        impl ModuleService for Named {
            fn module(&self) -> ModuleName {
                self.0
            }
            fn identity(&self) -> ServerIdentity {
                ServerIdentity::new("x", "0")
            }
        }
        let got = Named(ModuleName::new(name)).provider();
        assert_eq!(got.as_str(), provider);
    }
    let longest = ModuleName::new("a123456789-123456789-123456789-123456789");
    assert!(
        fs_kernel_types::ProviderName::parse(&format!("module-{}", longest.as_str())).is_ok(),
        "the longest name with its prefix is a provider name"
    );
}

/// NS5 was a timing race (a count of the service's own asks decided "empty door" or not): the held owner does not race, so
/// the kit rows hold 100 times, eight services at a time (load).
#[test]
fn the_kit_rows_hold_under_load() {
    let workers: Vec<_> = (0..8)
        .map(|_| {
            std::thread::spawn(|| {
                for _ in 0..13 {
                    let own = OwnHello {
                        level: 2,
                        provider: "note",
                    };
                    late_rows(Late, &["notes@1.0.0"], &["note.create"], own);
                }
            })
        })
        .collect();
    for worker in workers {
        worker.join().expect("a kit row failed under load");
    }
}
