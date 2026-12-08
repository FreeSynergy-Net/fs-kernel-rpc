//! `hold_linked`: several modules on one thread - the order of needs, the owner from one source, the seats of the root, the
//! redeem-only links, and the end of one module that waits for its writes.
//!
//! Pattern: Test (in-process, jobs of `Hold::call`; the makers are test doubles over the notes module).
#![allow(clippy::field_reassign_with_default)]

mod guarded_support;

use std::collections::BTreeMap;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::ThreadId;
use std::time::Duration;

use capnp::capability::{Client, FromClientHook};
use fs_interfaces::formsource_capnp::form_source;
use fs_interfaces::object::{Command, Keyed, Registry};
use fs_interfaces::owner::fake::person;
use fs_rpc::{
    Caller, CatalogFile, Composition, Guarded, Hold, Made, Maker, OsUserIsPerson, PerConnection,
    Redeemable, Start, Stop, Underway, hold_linked,
};
use fs_types::PersonRef;
use futures::future::LocalBoxFuture;
use guarded_support::client::{ALICE, BOB, invoke_if};
use guarded_support::{CREATE, Notes, Rules};

const LIMIT: Duration = Duration::from_secs(10);

/// What a maker saw when it made its module.
#[derive(Default)]
struct Seen {
    makes: AtomicUsize,
    thread: Mutex<Option<ThreadId>>,
    owner: Mutex<Option<PersonRef>>,
    links: Mutex<Vec<String>>,
    refused_send: Mutex<Option<String>>,
    ending: Mutex<Option<(Stop, Underway)>>,
    written: Arc<AtomicBool>,
}

struct TestMaker {
    key: &'static str,
    needs: &'static [&'static str],
    me: Option<&'static str>,
    fails: bool,
    /// `make` leaves a slow write in the work under way.
    writes_at_start: bool,
    rules: Rules,
    seen: Arc<Seen>,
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

fn slow_write(underway: Underway, written: Arc<AtomicBool>) {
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
            *seen.ending.lock().unwrap() = Some((start.stop(), start.underway()));
            for other in ["a", "b", "c"] {
                if let Some(link) = start.link(other) {
                    seen.links.lock().unwrap().push(other.to_owned());
                    let sent = link.send(Command::new("Note", "Create", CREATE)).await;
                    *seen.refused_send.lock().unwrap() = sent.err().map(|r| r.detail);
                }
            }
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

fn maker(key: &'static str, needs: &'static [&'static str]) -> (TestMaker, Arc<Seen>) {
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

fn source() -> (TestMaker, Arc<Seen>) {
    let (mut a, seen) = maker("a", &[]);
    a.me = Some(ALICE);
    (a, seen)
}

fn registry(makers: Vec<TestMaker>) -> Arc<Registry<dyn Maker>> {
    let mut all: Registry<dyn Maker> = Registry::new();
    for one in makers {
        all.register(Box::new(one)).unwrap();
    }
    Arc::new(all)
}

fn composition() -> Composition {
    Composition::new("a", |key| std::path::PathBuf::from("unused").join(key))
}

fn create(hold: &Hold) -> (bool, u16) {
    hold.call(
        Box::new(|c| {
            Box::pin(async move {
                let c: form_source::Client = FromClientHook::new(c.hook);
                let w = invoke_if(&c, CREATE, "", &[("text", "x")], "").await;
                Ok((w.failed, w.status))
            })
        }),
        LIMIT,
    )
    .unwrap()
}

fn refusal(result: io::Result<BTreeMap<String, Hold>>) -> io::ErrorKind {
    match result {
        Ok(_) => panic!("the modules were held"),
        Err(e) => e.kind(),
    }
}

/// `c` is named before `b` by its key order and needs it: made after it, on the same thread, with the owner of `a` although
/// `b` claims another one. Only needed modules are linked, and the link cannot send.
#[test]
fn modules_share_a_thread_and_get_the_owner_of_the_one_source() {
    let (a, seen_a) = source();
    let (mut b, seen_b) = maker("c", &["a"]);
    b.me = Some(BOB);
    let (c, seen_c) = maker("b", &["c"]);
    let rules = c.rules.clone();
    let held = hold_linked(
        composition().with_actor(OsUserIsPerson),
        registry(vec![a, b, c]),
    )
    .unwrap();
    assert_eq!(held.len(), 3);
    let thread = seen_a.thread.lock().unwrap().unwrap();
    assert_eq!(*seen_b.thread.lock().unwrap(), Some(thread));
    assert_eq!(*seen_c.thread.lock().unwrap(), Some(thread));
    assert_eq!(*seen_a.owner.lock().unwrap(), None);
    assert_eq!(*seen_b.owner.lock().unwrap(), Some(person(ALICE)));
    assert_eq!(*seen_c.owner.lock().unwrap(), Some(person(ALICE)));
    assert_eq!(*seen_b.links.lock().unwrap(), vec!["a"]);
    assert_eq!(*seen_c.links.lock().unwrap(), vec!["c"]);
    assert_eq!(
        seen_c.refused_send.lock().unwrap().as_deref(),
        Some("redeem-only")
    );
    assert_eq!(create(&held["b"]), (false, 0));
    assert_eq!(
        rules.asked.lock().unwrap().last().unwrap().person,
        person(ALICE)
    );
}

/// A root that says nothing about who is a person gets bots: nothing is written.
#[test]
fn without_an_actor_source_the_handle_is_a_bot() {
    let (a, _) = source();
    let held = hold_linked(composition(), registry(vec![a])).unwrap();
    assert_eq!(create(&held["a"]), (true, 403));
}

/// Dropping one handle asks its stop and waits for its write; the other module still answers.
#[test]
fn dropping_one_handle_waits_for_its_write_and_leaves_the_others() {
    let (a, _) = source();
    let (b, seen_b) = maker("b", &["a"]);
    let mut held = hold_linked(
        composition().with_actor(OsUserIsPerson),
        registry(vec![a, b]),
    )
    .unwrap();
    let hold = held.remove("b").unwrap();
    let (stop, underway) = seen_b.ending.lock().unwrap().clone().unwrap();
    let written = seen_b.written.clone();
    let flag = written.clone();
    hold.call(
        Box::new(move |_| {
            Box::pin(async move {
                slow_write(underway, flag);
                tokio::task::yield_now().await;
                Ok(())
            })
        }),
        LIMIT,
    )
    .unwrap();
    assert!(!written.load(Ordering::SeqCst));
    drop(hold);
    assert!(written.load(Ordering::SeqCst));
    // The stop was asked: the wait ends at once.
    futures::executor::block_on(stop.requested());
    assert_eq!(create(&held["a"]), (false, 0));
}

/// A module that asks its own stop ends; its handle answers `NotConnected`, the others go on.
#[test]
fn a_requested_stop_ends_that_module_only() {
    let (a, _) = source();
    let (b, seen_b) = maker("b", &[]);
    let held = hold_linked(
        composition().with_actor(OsUserIsPerson),
        registry(vec![a, b]),
    )
    .unwrap();
    seen_b.ending.lock().unwrap().as_ref().unwrap().0.request();
    let ended = (0..100).any(|_| {
        std::thread::sleep(Duration::from_millis(10));
        held["b"]
            .call(Box::new(|_| Box::pin(async { Ok(()) })), LIMIT)
            .is_err_and(|e| e.kind() == io::ErrorKind::NotConnected)
    });
    assert!(ended);
    assert_eq!(create(&held["a"]), (false, 0));
}

#[test]
fn needs_that_cannot_be_met_make_nothing() {
    for needs in [&["gone"] as &'static [&'static str], &["b"]] {
        let (a, seen_a) = source();
        let (b, _) = maker("b", needs);
        let result = hold_linked(composition(), registry(vec![a, b]));
        assert_eq!(refusal(result), io::ErrorKind::InvalidInput);
        assert_eq!(seen_a.makes.load(Ordering::SeqCst), 0);
    }
    let (mut a, _) = source();
    a.needs = &["b"];
    let (b, _) = maker("b", &[]);
    let result = hold_linked(composition(), registry(vec![a, b]));
    assert_eq!(refusal(result), io::ErrorKind::InvalidInput);
}

/// No owner from the source: nobody else is made.
#[test]
fn a_source_without_an_owner_stops_the_start() {
    let (a, _) = maker("a", &[]);
    let (b, seen_b) = maker("b", &[]);
    let result = hold_linked(composition(), registry(vec![a, b]));
    assert_eq!(refusal(result), io::ErrorKind::NotFound);
    assert_eq!(seen_b.makes.load(Ordering::SeqCst), 0);
}

/// A later maker fails: the error comes back, and what an earlier one was writing is finished first.
#[test]
fn a_failing_maker_waits_for_the_writes_of_those_before_it() {
    let (mut a, seen_a) = source();
    a.writes_at_start = true;
    let (mut b, _) = maker("b", &["a"]);
    b.fails = true;
    let result = hold_linked(composition(), registry(vec![a, b]));
    assert_eq!(refusal(result), io::ErrorKind::Other);
    assert!(seen_a.written.load(Ordering::SeqCst));
}
