//! The conditions of a permit are really asked (S33): through `about()`, by makers with declared argument names.
//!
//! Pattern: Test double (a maker that records what it was given; a link nobody is behind).
#![allow(clippy::field_reassign_with_default, clippy::similar_names)]
#![allow(clippy::unnecessary_literal_bound)] // the signature is the trait's

mod guarded_profile_support;
mod guarded_support;
mod reach_support;
mod typed_support;

use crate::typed_support::keys;
use std::sync::{Arc, Mutex};

use fs_kernel_interfaces::module::{Applied, Page, PageQuery, Refusal, Value};
use fs_kernel_interfaces::object::{
    Answer, Answering, Bound, Budget, Command, Condition, ConditionMaker, ConditionSpec, Dispatch,
    Keyed, Makers, Node, Permit, Reply, SECONDS, SPEC_DEPTH_MAX, SPEC_NODES_MAX, SPEC_TEXT_MAX,
    STEPS, TreeAsk,
};
use fs_kernel_types::{KindName, Utc};
use fs_kernel_way::Caller;
use fs_rpc::{ABOUT_RUN, ABOUT_SENDER, Conditions, Ports};
use guarded_profile_support::{ports, start};
use guarded_support::client::{ALICE, run};
use guarded_support::{CREATE, declaration};

struct NoBus;

fn nobody<T: 'static>() -> Reply<'static, T> {
    Box::pin(std::future::ready(Err(Refusal::forbidden("nobody"))))
}

impl Dispatch for NoBus {
    fn send(&self, _: Command) -> Reply<'_, Applied> {
        nobody()
    }
    fn page<'a>(&'a self, _: &'a KindName, _: PageQuery) -> Reply<'a, Page> {
        nobody()
    }
    fn tree(&self, _: TreeAsk) -> Reply<'_, Node> {
        nobody()
    }
}

struct Fixed(Answer);

impl Condition for Fixed {
    fn fulfilled<'a>(&'a self, _: &'a dyn Dispatch, _: Utc) -> Answering<'a> {
        Box::pin(std::future::ready(self.0))
    }
}

type Given = Arc<Mutex<Vec<Vec<Value>>>>;

/// The maker `test.is`: records its arguments, answers what it is set to.
struct Is(Given, Answer);

impl Keyed for Is {
    fn key(&self) -> &str {
        "test.is"
    }
}

impl ConditionMaker for Is {
    fn make(&self, bound: &Bound, _: &dyn Makers) -> Result<Box<dyn Condition>, Refusal> {
        // What was stored, then what it is asked about: the two come apart.
        let got = [bound.args(), bound.facts()].concat();
        self.0.lock().expect("given").push(got);
        Ok(Box::new(Fixed(self.1)))
    }
}

fn spec(kind: &str, args: &[(&str, &str)]) -> ConditionSpec {
    let mut spec = ConditionSpec::default();
    spec.kind = kind.into();
    spec.args = args.iter().map(|(p, t)| Value::new(p, t)).collect();
    spec
}

/// One command under a permit with the one condition `stored`; the maker answers `answer`. Says: cleared? and what the maker got.
async fn ask(stored: ConditionSpec, answer: Answer) -> (bool, Vec<Vec<Value>>, String) {
    let budget = Budget::of([(STEPS, 5), (SECONDS, 3600)]);
    let permit = Permit::of(keys([CREATE]), vec![stored], budget).expect("permit");
    let given = Given::default();
    let conditions = Conditions::new(NoBus)
        .with(Is(given.clone(), answer), &["level"])
        .expect("registered");
    let p: Ports = ports(&[("sealed", permit)]).with_conditions(conditions);
    let of = start("alice", "sealed");
    let seat = p
        .seat(&Caller::made_up("runalice", None), Some(of.clone()))
        .expect("a seat");
    let ok = p
        .clears_declared(&seat, &declaration(), CREATE, Utc::from_millis(0))
        .await
        .is_ok();
    let got = given.lock().expect("given").clone();
    (ok, got, of.id().to_owned())
}

#[test]
fn a_condition_is_asked_about_this_run_and_this_person() {
    run(async {
        let (ok, got, id) = ask(spec("test.is", &[("level", "1")]), Answer::Yes).await;
        assert!(ok);
        assert_eq!(
            got,
            [vec![
                Value::new("level", "1"),
                Value::new(ABOUT_RUN, &id),
                Value::new(ABOUT_SENDER, ALICE),
            ]]
        );
        for answer in [Answer::No, Answer::Open] {
            assert!(!ask(spec("test.is", &[]), answer).await.0, "{answer:?}");
        }
    });
}

/// A stored description never says who it is about: `about()` refuses it, the maker is never called.
#[test]
fn a_stored_description_that_names_who_is_meant_is_refused() {
    run(async {
        let stored = spec("test.is", &[(ABOUT_SENDER, "urn:uuid:somebody-else")]);
        let (ok, got, _) = ask(stored, Answer::Yes).await;
        assert!(!ok && got.is_empty());
    });
}

#[test]
fn an_unknown_argument_name_is_refused() {
    run(async {
        let (ok, got, _) = ask(spec("test.is", &[("sender", "x")]), Answer::Yes).await;
        assert!(!ok && got.is_empty());
    });
}

#[test]
fn a_kind_nobody_registered_clears_nothing() {
    run(async {
        assert!(!ask(spec("run.sealed", &[]), Answer::Yes).await.0);
    });
}

/// Card N1: `about()` checks no border and a leaf never measures one, so the door does, before anything is built.
#[test]
fn a_stored_description_beyond_the_borders_is_never_built() {
    run(async {
        let long = "x".repeat(SPEC_TEXT_MAX + 1);
        let mut wide = spec("test.is", &[]);
        wide.parts = vec![spec("test.is", &[]); SPEC_NODES_MAX];
        let mut deep = spec("test.is", &[]);
        for _ in 0..SPEC_DEPTH_MAX {
            let part = deep;
            deep = spec("test.is", &[]);
            deep.parts = vec![part];
        }
        for stored in [spec("test.is", &[("level", &long)]), wide, deep] {
            let (ok, got, _) = ask(stored, Answer::Yes).await;
            assert!(!ok && got.is_empty());
        }
        let inside = "x".repeat(SPEC_TEXT_MAX);
        assert!(
            ask(spec("test.is", &[("level", &inside)]), Answer::Yes)
                .await
                .0
        );
    });
}
