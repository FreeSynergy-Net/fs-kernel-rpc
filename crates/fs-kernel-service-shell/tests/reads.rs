//! The declared read links come from the shell, the same in `serve` and `serve_late`; an unlisted pair stops the start.
//! The rows of the link itself are in `fs-rpc` (`guarded/socket/tests.rs`).
//!
//! Pattern: Test double (Spy module) over both entry points.

mod support;

use std::cell::RefCell;
use std::io::{self, Write};
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use fs_kernel_interfaces::object::{Command, Dispatch};
use fs_kernel_interfaces::owner::LocalOwner;
use fs_kernel_service_shell::{DoorStart, ModuleName, ModuleService, Words, serve, serve_late};
use fs_kernel_types::{CheckedName as _, CommandKey, KindName, ProviderName};
use fs_rpc::{KindSet, ReadsAt, ServerIdentity, Shared, Start};
use support::Me;

/// Declares it reads `neighbour`; records what the link of its start value says to a command, then ends the start.
#[derive(Clone)]
struct Reads {
    neighbour: &'static str,
    said: Rc<RefCell<Vec<String>>>,
}

impl ModuleService for Reads {
    fn module(&self) -> ModuleName {
        ModuleName::new("packages")
    }
    fn identity(&self) -> ServerIdentity {
        ServerIdentity::new("fs-package-service", "0.0.0")
    }
}

fn offers() -> KindName {
    KindName::parse("SoftwareOffer").expect("a kind")
}

impl DoorStart for Reads {
    type Doors = Shared;

    fn reads_at(&self) -> Vec<ReadsAt> {
        let module = ProviderName::parse(self.neighbour).expect("a name");
        vec![ReadsAt::new(module, KindSet::of([offers()]))]
    }

    async fn doors(&self, start: &Start) -> io::Result<Self::Doors> {
        let key = CommandKey::parse("offer.take").expect("a key");
        let sent = start
            .neighbours()
            .send(Command::new(offers(), "Create", &key))
            .await;
        let said = sent.map_or_else(|no| no.detail().to_owned(), |_| "sent".to_owned());
        self.said.borrow_mut().push(said);
        Err(io::Error::other("seen enough"))
    }
}

#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<u8>>>);

impl Write for Lines {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().expect("lines").extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Start `neighbour`'s reader through one of the two entry points: the exit code, the lines and what the doors saw.
fn started(
    neighbour: &'static str,
    entry: fn(Reads, Words, Lines) -> ExitCode,
) -> (String, String, Vec<String>) {
    let dir = tempfile::tempdir().expect("a folder");
    let words: Words = [
        "--socket".as_ref(),
        dir.path().join("s").as_os_str(),
        "--data".as_ref(),
        dir.path().join("data").as_os_str(),
    ]
    .into_iter()
    .map(std::ffi::OsStr::to_os_string)
    .collect();
    let said = Rc::default();
    let service = Reads {
        neighbour,
        said: Rc::clone(&said),
    };
    let lines = Lines::default();
    let code = entry(service, words, lines.clone());
    let text = String::from_utf8(lines.0.lock().expect("lines").clone()).expect("text");
    let seen = said.borrow().clone();
    (format!("{code:?}"), text, seen)
}

#[allow(clippy::needless_pass_by_value)] // the shape of both entries
fn at_once(service: Reads, words: Words, mut lines: Lines) -> ExitCode {
    let owner: &dyn LocalOwner = &Me;
    serve(&service, words, owner, &mut lines)
}

fn waiting(service: Reads, words: Words, lines: Lines) -> ExitCode {
    serve_late(service, words, Me, lines)
}

#[test]
fn both_starts_hand_over_the_declared_link() {
    for entry in [at_once, waiting] {
        let (_, _, seen) = started("catalog", entry);
        assert_eq!(seen, ["read-only"]);
    }
}

#[test]
fn both_starts_refuse_a_pair_that_is_not_listed() {
    for entry in [at_once, waiting] {
        let (code, said, seen) = started("person", entry);
        assert_eq!(code, format!("{:?}", ExitCode::FAILURE));
        assert!(said.contains("not on the list"), "{said}");
        assert!(seen.is_empty(), "no door is opened");
    }
}
