//! `Guarded`, step (2b): the profile of the seat is asked BEFORE the rules of the module (PR-2, card S27/S30/S32).
//!
//! Pattern: Test (in-process, no socket; a fake `Permits` stands for the store of profiles). A run seat is made by `connect_run`; the
//! profile is fixed there. Every refusal must leave `apply` and, for a command outside the permit, the rules of the module untouched.
#![allow(clippy::field_reassign_with_default, clippy::similar_names)]

mod guarded_support;

use std::collections::HashMap;

use fs_interfaces::module::Actor;
use fs_interfaces::object::{Budget, ConditionSpec, Permit, Permits, ProfileRef, Reply, STEPS};
use fs_interfaces::owner::fake::person;
use fs_rpc::{Caller, Guarded, Ports};
use guarded_support::client::{ALICE, BOB, invoke, run};
use guarded_support::{CREATE, Notes, Rules, SET};

/// Pattern: Test double (Fake) - the permits of the named profiles; a name that is not in the map is unknown.
struct FakePermits(HashMap<String, Permit>);

impl Permits for FakePermits {
    fn permit<'a>(&'a self, profile: &'a ProfileRef) -> Reply<'a, Permit> {
        let found = self.0.get(profile.name()).cloned();
        Box::pin(std::future::ready(found.ok_or_else(|| {
            fs_interfaces::module::Refusal::forbidden("unknown-profile")
        })))
    }
}

fn profile(name: &str) -> ProfileRef {
    ProfileRef::named(name).expect("a name")
}

fn permit(commands: &[&str], steps: u64) -> Permit {
    Permit::of(
        commands.iter().copied(),
        Vec::new(),
        Budget::of([(STEPS, steps)]),
    )
    .expect("permit")
}

/// A connection whose id starts with `run` is a bot, everything else a person; `alice`/`runalice` are Alice, `runbob` is Bob.
fn ports(permits: &[(&str, Permit)]) -> Ports {
    let map = permits
        .iter()
        .map(|(n, p)| ((*n).to_owned(), p.clone()))
        .collect();
    Ports::new(
        |c: &Caller| {
            if c.id().starts_with("run") {
                Actor::Bot
            } else {
                Actor::Person
            }
        },
        |c: &Caller| match c.id() {
            "alice" | "runalice" | "runnobody" => Some(person(ALICE)),
            "bob" | "runbob" => Some(person(BOB)),
            _ => None,
        },
    )
    .with_permits(FakePermits(map))
}

fn guarded(permits: &[(&str, Permit)]) -> (Guarded<Notes>, Rules) {
    let rules = Rules::default();
    (
        Guarded::new(Notes::new(rules.clone()), ports(permits)),
        rules,
    )
}

fn seat(
    g: &Guarded<Notes>,
    id: &str,
    name: &str,
) -> fs_interfaces::formsource_capnp::form_source::Client {
    g.connect_run(&Caller::new(id, None), profile(name))
}

fn plain(g: &Guarded<Notes>, id: &str) -> fs_interfaces::formsource_capnp::form_source::Client {
    g.connect(&Caller::new(id, None))
}

/// A command the permit does not list is refused with 403, `apply` never runs, and the rules of the module are not even asked.
#[test]
fn refused_outside_the_permit() {
    run(async {
        let (g, rules) = guarded(&[("narrow", permit(&[CREATE], 10))]);
        let c = seat(&g, "runalice", "narrow");
        let w = invoke(&c, SET, "note-1", &[("text", "x")]).await;
        assert_eq!((w.failed, w.status), (true, 403), "{w:?}");
        assert!(g.core().applied.borrow().is_empty());
        assert!(
            rules.asked.lock().unwrap().is_empty(),
            "2b comes before `may`"
        );
        let ok = invoke(&c, CREATE, "", &[("text", "hi")]).await;
        assert!(!ok.failed, "{ok:?}");
    });
}

/// S30: a bot without a profile is refused like the empty permit: a command any permit would list, and one no permit lists.
#[test]
fn bot_seat_without_profile_is_refused_listed_and_unlisted() {
    run(async {
        let (g, _) = guarded(&[("narrow", permit(&[CREATE], 10))]);
        let c = plain(&g, "runalice");
        for command in [CREATE, "note.unlisted"] {
            let w = invoke(&c, command, "", &[("text", "x")]).await;
            assert_eq!((w.failed, w.status), (true, 403), "{command}: {w:?}");
        }
        assert!(g.core().applied.borrow().is_empty());
    });
}

/// S27: the N+1st step is refused, and two commands of one run sent together do not both pass at limit - 1.
#[test]
fn the_n_plus_first_step_is_refused_and_two_at_once_do_not_both_pass() {
    run(async {
        let (g, _) = guarded(&[("two", permit(&[CREATE], 2)), ("one", permit(&[CREATE], 1))]);
        let c = seat(&g, "runalice", "two");
        for _ in 0..2 {
            assert!(!invoke(&c, CREATE, "", &[("text", "a")]).await.failed);
        }
        let third = invoke(&c, CREATE, "", &[("text", "a")]).await;
        assert_eq!((third.failed, third.status), (true, 403), "{third:?}");
        assert_eq!(g.core().applied.borrow().len(), 2);

        let (g, _) = guarded(&[("one", permit(&[CREATE], 1))]);
        let c = seat(&g, "runalice", "one");
        let (a, b) = futures::join!(
            invoke(&c, CREATE, "", &[("text", "a")]),
            invoke(&c, CREATE, "", &[("text", "b")])
        );
        assert_eq!(
            [a.failed, b.failed].iter().filter(|f| !**f).count(),
            1,
            "{a:?} {b:?}"
        );
        assert_eq!(g.core().applied.borrow().len(), 1);
    });
}

/// A permit with a condition is refused while the condition is `Open` (no way to ask it yet: fail closed).
#[test]
fn a_permit_with_a_condition_is_refused_while_it_is_open() {
    run(async {
        let mut spec = ConditionSpec::default();
        spec.kind = "run.sealed".into();
        let with = Permit::of([CREATE], vec![spec], Budget::of([(STEPS, 10)])).expect("permit");
        let (g, _) = guarded(&[("sealed", with)]);
        let w = invoke(
            &seat(&g, "runalice", "sealed"),
            CREATE,
            "",
            &[("text", "x")],
        )
        .await;
        assert_eq!((w.failed, w.status), (true, 403), "{w:?}");
        assert!(g.core().applied.borrow().is_empty());
    });
}

/// A person without a profile is unchanged: the rules of the module decide, no permit is read.
#[test]
fn a_person_without_a_profile_is_unchanged() {
    run(async {
        let (g, rules) = guarded(&[]);
        let w = invoke(&plain(&g, "alice"), CREATE, "", &[("text", "hi")]).await;
        assert!(!w.failed, "{w:?}");
        assert_eq!(rules.asked.lock().unwrap().len(), 1);
    });
}

/// A profile named in the arguments (or the record) is ignored: the seat has the profile it was made with, or none.
#[test]
fn a_profile_named_in_the_arguments_is_ignored() {
    run(async {
        let (g, _) = guarded(&[
            ("wide", permit(&[CREATE, SET], 10)),
            ("narrow", permit(&[CREATE], 10)),
        ]);
        let args = [("profile", "wide"), ("text", "x")];
        let bot = plain(&g, "runalice");
        assert_eq!(
            invoke(&bot, CREATE, "wide", &args).await.status,
            403,
            "no profile, one named"
        );
        let narrow = seat(&g, "runalice", "narrow");
        let w = invoke(&narrow, SET, "note-1", &args).await;
        assert_eq!((w.failed, w.status), (true, 403), "{w:?}");
        assert!(g.core().applied.borrow().is_empty());
    });
}

/// An unknown profile is refused (never the empty permit by silence, never "no profile = free"); so is any profile when no store is wired.
#[test]
fn an_unknown_profile_is_refused() {
    run(async {
        let (g, _) = guarded(&[("narrow", permit(&[CREATE], 10))]);
        let w = invoke(&seat(&g, "runalice", "ghost"), CREATE, "", &[("text", "x")]).await;
        assert_eq!((w.failed, w.status), (true, 403), "{w:?}");
        let rules = Rules::default();
        let bare = Ports::new(|_: &Caller| Actor::Bot, |_: &Caller| Some(person(ALICE)));
        let g = Guarded::new(Notes::new(rules), bare);
        let w = invoke(&seat(&g, "x", "narrow"), CREATE, "", &[("text", "x")]).await;
        assert_eq!((w.failed, w.status), (true, 403), "no store wired: {w:?}");
        assert!(g.core().applied.borrow().is_empty());
    });
}

/// The permit never grants what the rules of the module refuse: it lists `note.set`, the owner is someone else.
#[test]
fn module_rules_still_refuse_what_the_permit_lists() {
    run(async {
        let (g, rules) = guarded(&[("setter", permit(&[CREATE, SET], 10))]);
        let made = invoke(&plain(&g, "alice"), CREATE, "", &[("text", "mine")]).await;
        assert!(!made.failed, "{made:?}");
        let w = invoke(
            &seat(&g, "runbob", "setter"),
            SET,
            "note-1",
            &[("text", "x")],
        )
        .await;
        assert_eq!((w.failed, w.status), (true, 403), "{w:?}");
        assert_eq!(g.core().applied.borrow().len(), 1);
        let asked = rules.asked.lock().unwrap();
        assert!(
            asked.iter().any(|a| a.command == SET),
            "the rules were asked after 2b let it pass"
        );
    });
}
