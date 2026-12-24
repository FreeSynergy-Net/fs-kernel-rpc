//! A linked start whose owner source tells NO owner (an empty store): it continues; a module that needs the owner is refused
//! `owner-no-me` per module (fail closed), one that does not works, and nobody gets an owner from the absence.
//!
//! Pattern: Test double (Fake + Spy) - each maker records whether its start value held an owner. Counter-proof (mutant, run
//! by hand): `Owner::handed_to` hands `with_owner(..)` of a made-up person for `NoMe` (row O3 turns red), or `stand_in_for`
//! always answers `None` (row O2 turns red).

use std::cell::RefCell;
use std::io;
use std::sync::Arc;

use capnp::capability::{Client, FromClientHook};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::Actor;
use fs_kernel_interfaces::object::{Keyed, Registry};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_types::PersonRef;
use futures::future::LocalBoxFuture;

use super::{Living, make_all};
use crate::guarded::guarded_support::client::{ALICE, invoke};
use crate::guarded::guarded_support::{CREATE, Notes, Rules};
use crate::linked::{CatalogFile, Composition, Made, Maker, OwnerNeed, Start};
use crate::{FixedActor, FixedPerson, Guarded, PerConnection};
use fs_kernel_way::Caller;

thread_local! {
    /// `(module, its start value held an owner)`, in the order they were made.
    static SEEN: RefCell<Vec<(&'static str, bool)>> = const { RefCell::new(Vec::new()) };
}

struct Source {
    me: Option<PersonRef>,
}

struct Module {
    key: &'static str,
    need: OwnerNeed,
}

struct Door(Guarded<Notes>, Option<PersonRef>);

impl PerConnection for Door {
    fn bootstrap(&mut self, caller: &Caller) -> Client {
        self.0.bootstrap(caller)
    }
}

impl Made for Door {
    fn me(&self) -> Option<PersonRef> {
        self.1.clone()
    }
}

fn door(
    key: &'static str,
    start: &Start,
    me: Option<PersonRef>,
) -> LocalBoxFuture<'static, io::Result<Box<dyn Made>>> {
    SEEN.with_borrow_mut(|seen| seen.push((key, start.owner().is_some())));
    let ports = start.ports_with(FixedPerson(person(ALICE)));
    let guarded = Guarded::new(Notes::new(Rules::default()), ports);
    Box::pin(async move { Ok(Box::new(Door(guarded, me)) as Box<dyn Made>) })
}

impl Keyed for Source {
    fn key(&self) -> &'static str {
        "a"
    }
}

impl Maker for Source {
    fn needs(&self) -> &[&str] {
        &[]
    }

    fn owner_need(&self) -> OwnerNeed {
        OwnerNeed::Optional
    }

    fn catalog(&self) -> &'static [CatalogFile] {
        &[]
    }

    fn make(&self, start: Start) -> LocalBoxFuture<'_, io::Result<Box<dyn Made>>> {
        door("a", &start, self.me.clone())
    }
}

impl Keyed for Module {
    fn key(&self) -> &str {
        self.key
    }
}

impl Maker for Module {
    fn needs(&self) -> &[&str] {
        &[]
    }

    fn owner_need(&self) -> OwnerNeed {
        self.need
    }

    fn catalog(&self) -> &'static [CatalogFile] {
        &[]
    }

    fn make(&self, start: Start) -> LocalBoxFuture<'_, io::Result<Box<dyn Made>>> {
        door(self.key, &start, None)
    }
}

async fn started(me: Option<PersonRef>) -> Vec<Living> {
    SEEN.with_borrow_mut(Vec::clear);
    let mut makers: Registry<dyn Maker> = Registry::new();
    makers.register(Box::new(Source { me })).expect("one");
    // `b` says nothing about the owner (the default: needs it); `c` says it does not.
    let b = Module {
        key: "b",
        need: OwnerNeed::Needs,
    };
    let c = Module {
        key: "c",
        need: OwnerNeed::Optional,
    };
    makers.register(Box::new(b)).expect("one");
    makers.register(Box::new(c)).expect("one");
    let root = Composition::new("a", |key| {
        crate::private_dir_proofs::test_places().join(key)
    })
    .with_link_actor("c", FixedActor(Actor::Person));
    make_all(&root, &Arc::new(makers)).await.expect("all made")
}

fn client(living: &mut [Living], key: &str) -> form_source::Client {
    let caller = Caller::made_up("in-process", None);
    let one = living.iter_mut().find(|l| l.key == key).expect("made");
    FromClientHook::new(one.module.bootstrap(&caller).hook)
}

fn seen(key: &str) -> Option<bool> {
    SEEN.with_borrow(|all| all.iter().find(|(k, _)| *k == key).map(|(_, owner)| *owner))
}

/// O1: no owner told: the start goes on, all three modules are there.
#[tokio::test(flavor = "current_thread")]
async fn o1_a_start_without_an_owner_continues() {
    let living = started(None).await;
    let keys: Vec<&str> = living.iter().map(|l| l.key.as_str()).collect();
    assert_eq!(keys.len(), 3);
    for key in ["a", "b", "c"] {
        assert!(keys.contains(&key), "{key}");
    }
}

/// O2: the module that needs the owner answers `owner-no-me` (`not-set-up-yet` 503) and is never made; the one that does not
/// need it works.
#[tokio::test(flavor = "current_thread")]
async fn o2_a_module_that_needs_the_owner_is_refused_owner_no_me_one_that_does_not_works() {
    let mut living = started(None).await;
    assert_eq!(seen("b"), None, "b is not made");
    let refused = invoke(&client(&mut living, "b"), CREATE, "", &[("text", "x")]).await;
    assert_eq!(
        (refused.failed, refused.kind.as_str(), refused.status),
        (true, "form-source-not-set-up-yet", 503)
    );
    assert_eq!(seen("c"), Some(false), "c is made");
    let wrote = invoke(&client(&mut living, "c"), CREATE, "", &[("text", "x")]).await;
    assert!(!wrote.failed, "{wrote:?}");
}

/// O3: nobody gets an owner from the absence: no start value holds one.
#[tokio::test(flavor = "current_thread")]
async fn o3_no_start_value_holds_an_owner_when_none_was_told() {
    let _living = started(None).await;
    assert_eq!((seen("a"), seen("c")), (Some(false), Some(false)));
}

/// O4: with an owner told, nothing changes: every module is made with it.
#[tokio::test(flavor = "current_thread")]
async fn o4_with_an_owner_every_module_is_made_with_it() {
    let _living = started(Some(person(ALICE))).await;
    assert_eq!((seen("b"), seen("c")), (Some(true), Some(true)));
}

/// O5: a module that needs the owner, with no owner and a key that is no provider name, is never made: the start is refused
/// (fail closed; it must not fall through to `make`).
#[tokio::test(flavor = "current_thread")]
async fn o5_a_needing_module_with_an_invalid_key_is_never_made() {
    SEEN.with_borrow_mut(Vec::clear);
    let mut makers: Registry<dyn Maker> = Registry::new();
    makers.register(Box::new(Source { me: None })).expect("one");
    let bad = Module {
        key: "Bad Key!",
        need: OwnerNeed::Needs,
    };
    makers.register(Box::new(bad)).expect("one");
    let root = Composition::new("a", |key| {
        crate::private_dir_proofs::test_places().join(key)
    });
    let refused = make_all(&root, &Arc::new(makers)).await.err();
    assert_eq!(refused.map(|e| e.kind()), Some(io::ErrorKind::InvalidInput));
    assert_eq!(seen("Bad Key!"), None, "not made");
}

/// O6 (card C2): the WINDOW of a module that was not made is the same refusal (503 not-set-up-yet), with no seat behind it.
#[tokio::test(flavor = "current_thread")]
async fn o6_the_window_of_a_module_that_was_not_made_is_refused_too() {
    let mut living = started(None).await;
    let program =
        fs_kernel_interfaces::module::ProgramName::of_installed("calendars").expect("a name");
    let caller = Caller::made_up("in-process", None);
    let one = living.iter_mut().find(|l| l.key == "b").expect("b");
    let window = one
        .module
        .window(&caller, crate::Attested::Program(program));
    let window: form_source::Client = FromClientHook::new(window.expect("a window").hook);
    let refused = invoke(&window, CREATE, "", &[("text", "x")]).await;
    assert_eq!(
        (refused.failed, refused.kind.as_str(), refused.status),
        (true, "form-source-not-set-up-yet", 503)
    );
}

thread_local! {
    /// The module keys whose data folder the root was asked for (card: nothing is minted for a module that is not made).
    static PLACED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// O7: a module that is not made gets nothing: its data folder is never asked for (no folder, no link, no seat), while the made
/// ones got theirs.
#[tokio::test(flavor = "current_thread")]
async fn o7_nothing_is_minted_for_a_module_that_is_not_made() {
    SEEN.with_borrow_mut(Vec::clear);
    PLACED.with_borrow_mut(Vec::clear);
    let mut makers: Registry<dyn Maker> = Registry::new();
    makers.register(Box::new(Source { me: None })).expect("one");
    makers
        .register(Box::new(Module {
            key: "b",
            need: OwnerNeed::Needs,
        }))
        .expect("one");
    makers
        .register(Box::new(Module {
            key: "c",
            need: OwnerNeed::Optional,
        }))
        .expect("one");
    let root = Composition::new("a", |key| {
        PLACED.with_borrow_mut(|all| all.push(key.to_owned()));
        crate::private_dir_proofs::test_places().join(key)
    });
    let _living = make_all(&root, &Arc::new(makers)).await.expect("all made");
    let placed = PLACED.with_borrow(Clone::clone);
    assert!(!placed.iter().any(|k| k == "b"), "{placed:?}");
    assert!(placed.iter().any(|k| k == "c"), "{placed:?}");
}
