//! `Guarded` asks the declaration and stamps (rows D1-D4, H7, H8, read words), each in BOTH link modes: the capability
//! called directly (a module linked in) and the same wrapper served on a socket.
//!
//! Pattern: Test; Strategy (`Link`: the two ways a program reaches the wrapper, one body of assertions for both).
#![cfg(unix)]
#![allow(clippy::result_large_err)]

mod guarded_support;
#[path = "guarded_support/link.rs"]
mod link;
mod reach_support;
mod typed_support;

use crate::typed_support::keys;
use std::rc::Rc;

use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::{Actor, KEY_SHOWN_MAX};
use fs_kernel_interfaces::object::{
    Budget, Frame, Permit, Permits, ProfileRef, Reply, SECONDS, STEPS, Trail,
};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_types::Utc;
use fs_kernel_way::Caller;
use fs_rpc::{Ports, Run};
use guarded_support::client::{ALICE, invoke_if, run};
use guarded_support::held::Held;
use guarded_support::{CREATE, LIST, Notes, Rules, SEAL};
use link::BOTH;

/// The one profile lists the commands that may pass step 2b in these tests.
struct Lists;

impl Permits for Lists {
    fn permit<'a>(&'a self, _: &'a ProfileRef) -> Reply<'a, Permit> {
        let permit = Permit::of(
            keys([CREATE, SEAL, "run.start"]),
            Vec::new(),
            Budget::of([
                (STEPS, 100),
                (SECONDS, 3600),
                (fs_kernel_interfaces::object::DEPTH, 4),
            ]),
        );
        Box::pin(std::future::ready(Ok(permit.expect("a permit"))))
    }
}

/// The notes behind a wrapper whose clock TICKS at every read: two reads of "now" give two values.
fn world(actor: Actor) -> (Held<Notes>, Rules) {
    let rules = Rules::default();
    let clock: std::sync::Arc<dyn fs_kernel_types::Clock> =
        std::sync::Arc::new(guarded_support::clock::TickClock::default());
    let ports =
        Ports::new(move |_: &Caller| actor, |_: &Caller| Some(person(ALICE))).with_permits(Lists);
    let g = Held::with_clock(Notes::new(rules.clone()), ports, clock);
    (g, rules)
}

async fn started(g: &Held<Notes>, frames: &[(&str, &str)]) -> Rc<Run> {
    let me = Caller::made_up("starter", None);
    let mut run: Option<Rc<Run>> = None;
    for (workflow, input) in frames {
        // The first run is started by the person at their own seat, every next one by the run before it.
        let by = match &run {
            None => {
                let ports =
                    Ports::new(|_: &Caller| Actor::Person, |_: &Caller| Some(person(ALICE)));
                ports.seat(&me, None)
            }
            Some(parent) => g.ports().seat(&me, Some(parent.clone())),
        }
        .expect("seat");
        let next = g
            .ports()
            .start_run(
                &by,
                ProfileRef::named("any").expect("a name"),
                Frame::new(workflow, input),
                Utc::from_millis(0),
            )
            .await
            .expect("started");
        run = Some(next);
    }
    run.expect("at least one frame")
}

fn untouched(g: &Held<Notes>, rules: &Rules) {
    assert!(g.core().sent.borrow().is_empty(), "the module was reached");
    assert!(
        rules.asked.lock().unwrap().is_empty(),
        "the rules were asked"
    );
}

/// The `detail` of a refused `invoke`.
async fn detail(c: &form_source::Client, key: &str) -> (u16, String) {
    let mut req = c.invoke_request();
    req.get().set_command(key);
    let r = req.send().promise.await.unwrap();
    let p = r.get().unwrap().get_problem().unwrap();
    let text = p.get_detail().unwrap().to_string().unwrap();
    (p.get_status(), text)
}

/// D1: a key outside the declaration reaches neither rules nor module - also for a bot the profile would refuse (the
/// declaration is asked first) - and its text comes back cut.
#[test]
fn d1_an_undeclared_key_reaches_neither_rules_nor_module() {
    run(async {
        let long = format!("note.\n<{}", "x".repeat(500));
        for link in BOTH {
            for actor in [Actor::Person, Actor::Bot] {
                let (g, rules) = world(actor);
                let (c, _keep) = link.open(&g, None).await;
                let (status, shown) = detail(&c, &long).await;
                assert_eq!(status, 404, "{link:?} {actor:?}");
                assert_eq!(shown.chars().count(), KEY_SHOWN_MAX, "{shown}");
                assert!(!shown.contains('\n') && !shown.contains('<'));
                for own in ["change.revert", "form.read", ""] {
                    assert_eq!(detail(&c, own).await.0, 404, "{own}");
                }
                untouched(&g, &rules);
            }
        }
    });
}

/// D2: a command for people only is refused for a bot and for a run of a person BEFORE profile and rules; the person at
/// their own connection gets through to the rules.
#[test]
fn d2_human_only_is_refused_for_a_bot_and_a_run_before_the_rules() {
    run(async {
        for link in BOTH {
            let (g, rules) = world(Actor::Bot);
            let (c, _keep) = link.open(&g, None).await;
            assert_eq!(
                detail(&c, SEAL).await,
                (403, "human-only".to_owned()),
                "{link:?}"
            );
            untouched(&g, &rules);

            let (g, rules) = world(Actor::Person);
            let of = started(&g, &[("w", "i")]).await;
            let (c, _keep) = link.open(&g, Some(of)).await;
            assert_eq!(
                detail(&c, SEAL).await,
                (403, "human-only".to_owned()),
                "{link:?}: the profile lists it"
            );
            untouched(&g, &rules);

            let (c, _keep) = link.open(&g, None).await;
            invoke_if(&c, SEAL, "note-1", &[], "").await;
            assert_eq!(rules.asked.lock().unwrap().len(), 1, "{link:?}");
        }
    });
}

/// A declared read word is `unsupported` 501 until the read door exists, before profile and rules.
#[test]
fn a_read_word_is_unsupported_before_profile_and_rules() {
    run(async {
        for link in BOTH {
            // A bot without a run: the profile step would say 403.
            let (g, rules) = world(Actor::Bot);
            let (c, _keep) = link.open(&g, None).await;
            let got = invoke_if(&c, LIST, "", &[], "").await;
            assert_eq!(
                (got.status, got.kind.as_str()),
                (501, "form-source-unsupported"),
                "{link:?}"
            );
            untouched(&g, &rules);
        }
    });
}

/// D3: the stamp's `at` is the `Ask.at` of the same command (the clock ticks at every read).
#[test]
fn d3_the_stamp_carries_the_instant_the_rules_were_asked_for() {
    run(async {
        for link in BOTH {
            let (g, rules) = world(Actor::Person);
            let (c, _keep) = link.open(&g, None).await;
            assert!(!invoke_if(&c, CREATE, "", &[("text", "x")], "").await.failed);
            let asked = rules.asked.lock().unwrap()[0].clone();
            assert_eq!(asked.command, CREATE);
            assert_eq!(g.core().sent.borrow()[0].at(), asked.at, "{link:?}");
        }
    });
}

/// D4 + H7 + H8: the stamp of a run seat carries the trail of ITS run and its profile; a person's own is empty.
#[test]
fn d4_the_stamp_of_a_run_carries_its_trail_and_profile() {
    run(async {
        for link in BOTH {
            let (g, _) = world(Actor::Person);
            let frames = [("outer", "a"), ("inner", "b")];
            let of = started(&g, &frames).await;
            let (c, _keep) = link.open(&g, Some(of)).await;
            assert!(!invoke_if(&c, CREATE, "", &[("text", "x")], "").await.failed);
            let (own, _keep2) = link.open(&g, None).await;
            assert!(
                !invoke_if(&own, CREATE, "", &[("text", "y")], "")
                    .await
                    .failed
            );

            let sent = g.core().sent.borrow();
            let expected =
                Trail::from_frames(frames.iter().map(|(w, i)| Frame::new(w, i)).collect());
            assert_eq!(sent[0].command().trail, expected, "{link:?}");
            assert_eq!(sent[0].who().actor(), Actor::Bot);
            assert_eq!(sent[0].profile().map(ProfileRef::name), Some("any"));
            assert_eq!(sent[1].command().trail, Trail::default());
            assert!(sent[1].profile().is_none());
        }
    });
}

/// LS-2: the clock in the ports is the clock of the door, and the stamp of a command carries its instant.
#[test]
fn the_door_asks_the_clock_of_its_ports() {
    run(async {
        let ports = Ports::new(|_: &Caller| Actor::Person, |_: &Caller| Some(person(ALICE)))
            .with_clock(guarded_support::clock::StepClock::at(4711).shared());
        let g = Held::new(Notes::new(Rules::default()), ports);
        let c = g.connect(&Caller::made_up("me", None));
        assert!(!invoke_if(&c, CREATE, "", &[("text", "x")], "").await.failed);
        let sent = g.core().sent.borrow();
        assert_eq!(sent[0].at(), Utc::from_millis(4711));
    });
}
