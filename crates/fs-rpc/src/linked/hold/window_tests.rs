//! The attestation of the program's WINDOW (`Composition::with_window_attested`): applied to the one connection of each
//! `Hold` and to nothing else (SECURITY; card 5b, rows W1-W4).
//!
//! Pattern: Test double (Spy) - a module that records which way its connection was made. Counter-proof (mutant, run by hand):
//! `redeemer_for` in `linked/maker.rs` builds its seat with `Some(Attested::Program(..))` in place of `bot_seat`: W2 turns red.

use std::io;
use std::sync::{Arc, Mutex};

use capnp::capability::Client;
use fs_kernel_interfaces::module::ProgramName;
use fs_kernel_interfaces::object::{Keyed, Registry};
use fs_kernel_types::CheckedName as _;
use futures::future::LocalBoxFuture;

use super::{Living, make_all};
use crate::guarded::guarded_support::client::ALICE;
use crate::guarded::guarded_support::{Notes, Rules};
use crate::linked::{CatalogFile, Composition, Made, Maker, Redeemable, Start, hold_linked};
use crate::{Attested, FixedPerson, Guarded, PerConnection, ProviderName};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_way::Caller;

/// How each connection of each module was made: `(module, program of the window)`; `None` = the plain way.
type Log = Arc<Mutex<Vec<(String, Option<ProgramName>)>>>;

struct Spy {
    key: &'static str,
    needs: &'static [&'static str],
    log: Log,
}

struct SpyDoor {
    key: &'static str,
    door: Guarded<Notes>,
    log: Log,
}

impl PerConnection for SpyDoor {
    fn bootstrap(&mut self, caller: &Caller) -> Client {
        self.log.lock().unwrap().push((self.key.to_owned(), None));
        self.door.bootstrap(caller)
    }
}

impl Made for SpyDoor {
    fn me(&self) -> Option<fs_kernel_types::PersonRef> {
        (self.key == "a").then(|| person(ALICE))
    }

    fn redeemable(&self) -> Option<&dyn Redeemable> {
        Some(&self.door)
    }

    fn window(&mut self, caller: &Caller, attested: Attested) -> Option<Client> {
        let Attested::Program(program) = &attested else {
            panic!("the window is handed a program only")
        };
        self.log
            .lock()
            .unwrap()
            .push((self.key.to_owned(), Some(program.clone())));
        Made::window(&mut self.door, caller, attested)
    }
}

impl Keyed for Spy {
    fn key(&self) -> &str {
        self.key
    }
}

impl Maker for Spy {
    fn needs(&self) -> &[&str] {
        self.needs
    }

    fn catalog(&self) -> &'static [CatalogFile] {
        &[]
    }

    fn make(&self, start: Start) -> LocalBoxFuture<'_, io::Result<Box<dyn Made>>> {
        let ports = start.ports_with(FixedPerson(person(ALICE)));
        let door = Guarded::new(Notes::new(Rules::default()), ports);
        let spy = SpyDoor {
            key: self.key,
            door,
            log: self.log.clone(),
        };
        Box::pin(async move { Ok(Box::new(spy) as Box<dyn Made>) })
    }
}

fn makers(log: &Log) -> Arc<Registry<dyn Maker>> {
    let mut all: Registry<dyn Maker> = Registry::new();
    for (key, needs) in [("a", &[][..]), ("b", &["a"][..])] {
        let spy = Spy {
            key,
            needs,
            log: log.clone(),
        };
        all.register(Box::new(spy)).expect("one maker per key");
    }
    Arc::new(all)
}

fn composition() -> Composition {
    Composition::new("a", |key| {
        crate::private_dir_proofs::test_places().join(key)
    })
}

fn program() -> ProgramName {
    ProgramName::of_installed("calendars").expect("a name")
}

/// What `hold_linked` did with each connection, after the connections were made (a call waits for the module thread).
fn windows(root: Composition) -> io::Result<Vec<(String, Option<ProgramName>)>> {
    let log = Log::default();
    let holds = hold_linked(root, makers(&log))?;
    let job = |_: Client| -> LocalBoxFuture<'static, io::Result<()>> { Box::pin(async { Ok(()) }) };
    for hold in holds.values() {
        hold.call(Box::new(job), std::time::Duration::from_secs(5))?;
    }
    let mut seen = log.lock().unwrap().clone();
    seen.sort();
    Ok(seen)
}

#[test]
fn w1_the_window_connection_of_every_hold_is_attested_as_the_program() {
    let root = composition().with_window_attested(Attested::Program(program()));
    let seen = windows(root).expect("served");
    let want = [("a", Some(program())), ("b", Some(program()))];
    assert_eq!(seen, want.map(|(k, p)| (k.to_owned(), p)));
}

/// The links between modules are made from the door, before and apart from the window: none carries the program.
#[tokio::test(flavor = "current_thread")]
async fn w2_a_link_between_modules_never_carries_the_window_stamp() {
    let root = composition().with_window_attested(Attested::Program(program()));
    let log = Log::default();
    let living: Vec<Living> = make_all(&root, &makers(&log)).await.expect("made");
    let door = living[0].module.redeemable().expect("a redeems");
    let link = door.redeemer_for("b", &root.caller());
    assert_eq!(link.program(), None);
}

#[test]
fn w3_without_the_call_the_window_is_not_attested() {
    let seen = windows(composition()).expect("served");
    assert_eq!(seen, [("a".to_owned(), None), ("b".to_owned(), None)]);
}

#[test]
fn w4_a_module_stamp_is_refused_for_the_window() {
    let module = Attested::Module(ProviderName::parse("a").expect("a name"));
    let refused = windows(composition().with_window_attested(module));
    let error = refused.expect_err("refused before anything starts");
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
}

/// A door that holds a MODULE attestation of its own and does not override `window`.
struct Forgetful(Guarded<Notes>);

impl PerConnection for Forgetful {
    fn bootstrap(&mut self, caller: &Caller) -> Client {
        self.0.bootstrap(caller)
    }
}

impl Made for Forgetful {}

/// W6 (card K1): the default `Made::window` hands no connection, so the module seat of the door never reaches the window.
/// Counter-proof (mutant, by hand): the default is `Some(self.bootstrap(caller))`.
#[test]
fn w6_a_door_that_forgets_to_override_gives_the_window_nothing() {
    let ports = Start::new(
        fs_kernel_trusted_path::PrivateDataDir::prepare(
            tempfile::tempdir().unwrap().path(),
            &crate::host_folder_check(),
        )
        .unwrap(),
        crate::OsUserIsPerson,
    )
    .ports_with(FixedPerson(person(ALICE)));
    let door = Guarded::new(Notes::new(Rules::default()), ports).with_attested(Attested::Module(
        ProviderName::parse("group").expect("a name"),
    ));
    let caller = Caller::made_up("1000", None);
    let window = Forgetful(door).window(&caller, Attested::Program(program()));
    assert!(window.is_none());
}
