//! What a linked module is handed of a neighbour, taken from the real start (`make_all`): redeem-only links, as a bot,
//! of the needed modules alone (SECURITY; CUT-linked-neighbour, tests 1, 2 and 6).
//!
//! Pattern: Test double (Fake + Spy) - each maker keeps the owners router its door got. Inside the crate: that router is
//! readable from nowhere else. Counter-proofs (mutants, run by hand): any `redeem-only` refusal of `proofs/links.rs`
//! answered otherwise; `bot_seat` -> `seat(.., None)` in `maker.rs`; `for l in living` in place of `needs` in `owners_of`.

use super::links::neighbours_of;
use crate::typed_support::{key, kind, sight};
use fs_kernel_interfaces::module::kinds;
use fs_kernel_interfaces::object::ObjectRef;
use fs_kernel_rights::KindSet;
use fs_kernel_types::{CheckedName, KindName};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io;
use std::rc::Rc;
use std::sync::Arc;

use capnp::capability::Client;
use fs_kernel_interfaces::module::{Actor, PageQuery, Refusal};
use fs_kernel_interfaces::object::{
    Command, Disclosure, Dispatch, Keyed, ProofAsk, Registry, Router, TreeAsk,
};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_types::PersonRef;
use futures::future::LocalBoxFuture;

use super::{Living, make_all};
use crate::guarded::guarded_support::client::ALICE;
use crate::guarded::guarded_support::{CREATE, Notes, Rules};
use crate::handled::ReadForms;
use crate::linked::{CatalogFile, Composition, Made, Maker, Redeemable, Start};
use crate::{FixedActor, FixedPerson, Guarded, PerConnection};
use fs_kernel_way::Caller;

thread_local! {
    static OWNERS: RefCell<BTreeMap<&'static str, Rc<Router>>> = RefCell::default();
}

struct Notebook {
    key: &'static str,
    needs: &'static [&'static str],
}

struct Door(Guarded<Notes>);

impl PerConnection for Door {
    fn bootstrap(&mut self, caller: &Caller) -> Client {
        self.0.bootstrap(caller)
    }
}

impl Made for Door {
    fn me(&self) -> Option<PersonRef> {
        Some(person(ALICE))
    }

    fn redeemable(&self) -> Option<&dyn Redeemable> {
        Some(&self.0)
    }
}

impl Keyed for Notebook {
    fn key(&self) -> &str {
        self.key
    }
}

impl Maker for Notebook {
    fn needs(&self) -> &[&str] {
        self.needs
    }

    fn catalog(&self) -> &'static [CatalogFile] {
        &[]
    }

    fn make(&self, start: Start) -> LocalBoxFuture<'_, io::Result<Box<dyn Made>>> {
        let ports = start.ports_with(FixedPerson(person(ALICE)));
        OWNERS.with_borrow_mut(|all| all.insert(self.key, ports.owners.clone()));
        let mut notes = Notes::new(Rules::default());
        notes.provider = self.key;
        let mut door = Guarded::new(notes, ports);
        // `a` alone issues proofs, as the person module does.
        if self.key == "a" {
            let forms = ReadForms::new("notes@1.0.0", "notes@1.0.0");
            door = door.provable("Note", &forms);
        }
        Box::pin(async move { Ok(Box::new(Door(door)) as Box<dyn Made>) })
    }
}

/// `a` owns notes and the root calls its links persons; `b` needs `a`, `c` needs nothing.
fn composition() -> Composition {
    Composition::new("a", |key| {
        crate::private_dir_proofs::test_places().join(key)
    })
    .with_link_actor("a", FixedActor(Actor::Person))
}

async fn started() -> Vec<Living> {
    let mut makers: Registry<dyn Maker> = Registry::new();
    let all: [(&str, &[&str]); 3] = [("a", &[]), ("b", &["a"]), ("c", &[])];
    for (key, needs) in all {
        let one = Box::new(Notebook { key, needs });
        makers.register(one).expect("one maker per key");
    }
    let makers = Arc::new(makers);
    make_all(&composition(), &makers).await.expect("all made")
}

fn owners(key: &str) -> Rc<Router> {
    OWNERS.with_borrow(|all| all[key].clone())
}

/// What `send`, `page`, `tree` and `prove` of `router` say about notes.
async fn refusals(router: &Router) -> [Option<Refusal>; 4] {
    let create = Command::new(kind("Note"), "Create", &key(CREATE));
    let mut query = PageQuery::default();
    query.form = "notes@1.0.0".to_owned();
    let tree = TreeAsk::new(
        &ObjectRef::new(kind("Note"), "note-1"),
        "notes@1.0.0",
        1,
        Disclosure::default(),
    );
    let sight = sight("Note", "note-1", "get");
    [
        router.send(create).await.err(),
        router.page(&kind("Note"), query).await.err(),
        router.tree(tree).await.err(),
        router.prove(ProofAsk::new(sight, "b")).await.err(),
    ]
}

#[tokio::test(flavor = "current_thread")]
async fn the_link_to_a_needed_module_redeems_and_nothing_else() {
    let _living = started().await;
    let redeem_only = Some(Refusal::forbidden("redeem-only"));
    assert_eq!(
        refusals(&owners("b")).await,
        [
            redeem_only.clone(),
            redeem_only.clone(),
            redeem_only,
            Some(Refusal::saying(&kinds::UNSUPPORTED, "prove")),
        ]
    );
}

#[tokio::test(flavor = "current_thread")]
async fn the_link_is_a_bot_although_the_root_calls_the_owners_links_persons() {
    let living = started().await;
    let caller = composition().caller();
    let door = living[0].module.redeemable().expect("a issues proofs");
    assert_eq!(living[0].key, "a");
    assert_eq!(
        composition().actor_of("a").actor(&caller),
        Actor::Person,
        "the root's word for a"
    );
    assert_eq!(door.redeemer_for("b", &caller).actor(), Some(Actor::Bot));
}

#[tokio::test(flavor = "current_thread")]
async fn a_module_that_does_not_need_the_owner_gets_no_link() {
    let _living = started().await;
    for key in ["a", "c"] {
        for refusal in refusals(&owners(key)).await {
            let unknown = Refusal::saying(&kinds::UNKNOWN_KIND, "Note");
            assert_eq!(refusal, Some(unknown), "{key}");
        }
    }
}

#[test]
fn a_module_that_needs_or_reads_nothing_gets_no_neighbour() {
    let caller = Caller::made_up("1000", None);
    let some = KindSet::of([KindName::parse("Note").expect("a kind")]);
    for (needs, reads) in [(&[][..], &some), (&["a"][..], &KindSet::NONE)] {
        let router = neighbours_of("test.holder", needs, reads, &[], &caller).expect("a router");
        let page = futures::executor::block_on(router.page(&kind("Note"), PageQuery::default()));
        assert!(page.is_err(), "nothing is routed");
    }
}
