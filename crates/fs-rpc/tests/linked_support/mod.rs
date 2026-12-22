//! The test makers of `linked_modules`.
//!
//! Pattern: Test double (Fake + Spy) - a maker over the notes module that records what its start value held.
#![allow(clippy::field_reassign_with_default)]

use std::io;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::ThreadId;
use std::time::Duration;

use capnp::capability::Client;
use fs_kernel_interfaces::object::{Keyed, Registry};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_interfaces::vault::conformance::{Sender, sender_stamp};
use fs_kernel_types::{PersonRef, Utc};
use fs_kernel_way::Caller;
use fs_rpc::{
    CatalogFile, Composition, Guarded, Made, Maker, PerConnection, Redeemable, Start, Stop,
    Underway,
};
use futures::future::LocalBoxFuture;

use crate::guarded_support::client::{ALICE, BOB};
use crate::guarded_support::{Notes, Rules};

/// What a maker saw when it made its module.
#[derive(Default)]
pub struct Seen {
    pub makes: AtomicUsize,
    pub thread: Mutex<Option<ThreadId>>,
    pub owner: Mutex<Option<PersonRef>>,
    pub self_caller: Mutex<Option<Caller>>,
    pub ending: Mutex<Option<(Stop, Underway)>>,
    pub written: Arc<AtomicBool>,
    /// The vault door of the start value gave `no-access` for `list` to a person's stamp (`None`: the maker was not made).
    pub vault_door_gives_nothing: Mutex<Option<bool>>,
}

pub struct TestMaker {
    pub key: &'static str,
    pub needs: &'static [&'static str],
    pub me: Option<&'static str>,
    pub fails: bool,
    /// `make` leaves a slow write in the work under way.
    pub writes_at_start: bool,
    pub rules: Rules,
    pub seen: Arc<Seen>,
}

struct TestModule {
    door: Guarded<Notes>,
    me: Option<PersonRef>,
}

impl PerConnection for TestModule {
    fn bootstrap(&mut self, caller: &Caller) -> Client {
        self.door.bootstrap(caller)
    }
}

impl Made for TestModule {
    fn me(&self) -> Option<PersonRef> {
        self.me.clone()
    }

    fn redeemable(&self) -> Option<&dyn Redeemable> {
        Some(&self.door)
    }
}

pub fn slow_write(underway: Underway, written: Arc<AtomicBool>) {
    tokio::task::spawn_local(async move {
        let _ = underway
            .run_to_end(async move {
                tokio::time::sleep(Duration::from_millis(300)).await;
                written.store(true, Ordering::SeqCst);
            })
            .await;
    });
}

impl Keyed for TestMaker {
    fn key(&self) -> &str {
        self.key
    }
}

impl Maker for TestMaker {
    fn needs(&self) -> &[&str] {
        self.needs
    }

    fn catalog(&self) -> &'static [CatalogFile] {
        &[]
    }

    fn make(&self, start: Start) -> LocalBoxFuture<'_, io::Result<Box<dyn Made>>> {
        Box::pin(async move {
            let seen = &self.seen;
            seen.makes.fetch_add(1, Ordering::SeqCst);
            *seen.thread.lock().unwrap() = Some(std::thread::current().id());
            *seen.owner.lock().unwrap() = start.owner().cloned();
            *seen.self_caller.lock().unwrap() = start.self_caller().cloned();
            *seen.ending.lock().unwrap() = Some((start.stop(), start.underway()));
            *seen.vault_door_gives_nothing.lock().unwrap() = Some(
                start
                    .vault_door()
                    .list(&sender_stamp(Sender::Person, Utc::from_millis(0)))
                    .await
                    .is_err(),
            );
            if self.writes_at_start {
                slow_write(start.underway(), seen.written.clone());
                tokio::task::yield_now().await;
            }
            if self.fails {
                return Err(io::Error::other("this maker fails"));
            }
            // The source of persons has no owner in its start value and brings its own.
            let ports = match self.me {
                Some(me) if start.owner().is_none() => {
                    start.ports_with(fs_rpc::FixedPerson(person(me)))
                }
                // A source that can serve but tells no owner.
                None if self.key == "a" => start.ports_with(fs_rpc::FixedPerson(person(BOB))),
                _ => start.ports()?,
            };
            Ok(Box::new(TestModule {
                door: Guarded::new(Notes::new(self.rules.clone()), ports),
                me: self.me.map(person),
            }) as Box<dyn Made>)
        })
    }
}

pub fn maker(key: &'static str, needs: &'static [&'static str]) -> (TestMaker, Arc<Seen>) {
    let seen = Arc::new(Seen::default());
    let maker = TestMaker {
        key,
        needs,
        me: None,
        fails: false,
        writes_at_start: false,
        rules: Rules::default(),
        seen: seen.clone(),
    };
    (maker, seen)
}

pub fn source() -> (TestMaker, Arc<Seen>) {
    let (mut a, seen) = maker("a", &[]);
    a.me = Some(ALICE);
    (a, seen)
}

pub fn registry(makers: Vec<TestMaker>) -> Arc<Registry<dyn Maker>> {
    let mut all: Registry<dyn Maker> = Registry::new();
    for one in makers {
        all.register(Box::new(one)).unwrap();
    }
    Arc::new(all)
}

/// The data folders of the test modules: one private root for the whole test process, a folder below it per module key.
pub fn places_root() -> &'static std::path::Path {
    static ROOT: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    ROOT.get_or_init(|| tempfile::tempdir().unwrap()).path()
}

pub fn composition() -> Composition {
    Composition::new("a", |key| places_root().join(key))
}
