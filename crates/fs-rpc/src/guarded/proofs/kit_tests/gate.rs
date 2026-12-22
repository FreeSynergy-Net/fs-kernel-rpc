//! The `sees` step of the door (OE-4b): a receiver of comments, an owner of tasks, and what is applied and used up.
//!
//! Pattern: Test over the real doors; the owner and the receiver are the Test Spy module of the kit. "Used up" is seen
//! from outside: a proof that was not redeemed still lets a good command through afterwards.

use crate::typed_support::{facts, key as typed_key, keys as typed_keys, kind, sight};
use fs_kernel_interfaces::object::Keyed as _;
use std::cell::RefCell;
use std::rc::Rc;

use fs_kernel_interfaces::module::{Actor, CommandFacts, Declaration, Refusal};
use fs_kernel_interfaces::object::{
    Budget, Command, DEPTH, Dispatch, Frame, Permit, Permits, ProfileRef, Proof, ProofAsk, Reply,
    Router, SECONDS, STEPS, not_shown,
};
use fs_kernel_types::Utc;

use super::super::super::{Guarded, Ports, Run};
use super::module::{Log, Rules, Tasks};
use super::{ALICE, AUDIENCE, BOB, local, seat, who};
use crate::handled::ReadForms;
use fs_kernel_way::Caller;

const SET: &str = "comment.set";
const TWO: &str = "comment.two";
const PIN: &str = "pin.set";

struct Listed;

impl Permits for Listed {
    fn permit<'a>(&'a self, profile: &'a ProfileRef) -> Reply<'a, Permit> {
        let keys: &[&str] = if *profile == ProfileRef::named("blind").expect("a name") {
            &[SET]
        } else {
            &["form.read", SET]
        };
        let budget = Budget::of([(STEPS, 100), (SECONDS, 3600), (DEPTH, 4)]);
        let permit = Permit::of(typed_keys(keys.iter().copied()), Vec::new(), budget);
        Box::pin(std::future::ready(Ok(permit.expect("a permit"))))
    }
}

struct Applied(Rc<RefCell<Vec<Command>>>);

fn module(commands: Vec<CommandFacts>) -> (Tasks, Applied) {
    let (steps, got) = (Log::default(), Rc::default());
    let tasks = Tasks {
        rules: Rules(steps.clone()),
        declared: Declaration::of(commands).expect("declared"),
        steps,
        got: Rc::clone(&got),
    };
    (tasks, Applied(got))
}

fn ports() -> Ports {
    Ports::new(
        |c: &Caller| match c.id() {
            "bot" => Actor::Bot,
            _ => Actor::Person,
        },
        |c: &Caller| Some(who(if c.id() == "b" { BOB } else { ALICE })),
    )
    .with_permits(Listed)
}

/// The owner of the tasks (and of `Pin`, which the receiver holds for its own).
fn owner() -> Guarded<Tasks> {
    let forms = ReadForms::new("rows@1", "one@1");
    Guarded::new(module(Vec::new()).0, ports())
        .provable("Task", &forms)
        .provable("Pin", &forms)
}

fn receiver(owner: Option<&Guarded<Tasks>>) -> (Guarded<Tasks>, Applied) {
    let fact = |key| facts(key, "Comment", "Update").seeing("target", "kind");
    let (tasks, applied) = module(vec![
        fact(SET),
        fact(TWO).seeing("also", "also_kind"),
        facts(PIN, "Pin", "Update").seeing("target", "kind"),
    ]);
    let mut owners = Router::new();
    if let Some(owner) = owner {
        let link = owner.redeemer(AUDIENCE, seat(owner, "a", None));
        owners.add(Box::new(link)).expect("one owner");
    }
    let door = Guarded::new(tasks, ports().with_owners(owners))
        .provable("Comment", &ReadForms::new("rows@1", "one@1"));
    (door, applied)
}

async fn proof(owner: &Guarded<Tasks>, caller: &str, kind: &str, record: &str) -> Proof {
    let sight = sight(kind, record, "get");
    let asker = owner.linked(seat(owner, caller, None));
    // The connection must live as long as the proof.
    let proof = asker.prove(ProofAsk::new(sight, AUDIENCE)).await;
    std::mem::forget(asker);
    proof.expect("a proof")
}

fn about(key: &str, args: &[(&str, &str)]) -> Command {
    let command = Command::new(kind("Comment"), "Update", &typed_key(key));
    args.iter()
        .fold(command, |c, (path, text)| c.arg(path, text))
}

const TASK: &[(&str, &str)] = &[("target", "t1"), ("kind", "Task")];

async fn send(door: &Guarded<Tasks>, caller: &str, command: Command) -> Result<(), Refusal> {
    let link = door.linked(seat(door, caller, None));
    link.send(command).await.map(|_| ())
}

#[test]
fn a_proof_shows_once_and_the_module_never_holds_it() {
    local(async {
        let o = owner();
        let (door, applied) = receiver(Some(&o));
        let p = proof(&o, "a", "Task", "t1").await;
        let command = about(SET, TASK).proving("target", p);
        assert_eq!(send(&door, "a", command.clone()).await, Ok(()));
        assert_eq!(send(&door, "a", command).await, Err(not_shown()));
        assert_eq!(applied.0.borrow().len(), 1);
        assert_eq!(applied.0.borrow()[0].proofs.len(), 0);
    });
}

#[test]
fn a_value_without_its_own_proof_for_its_own_caller_is_not_shown() {
    local(async {
        let o = owner();
        let (door, applied) = receiver(Some(&o));
        let p = proof(&o, "a", "Task", "t1").await;
        let bare = about(SET, TASK);
        let other_param = about(SET, TASK).proving("also", p.clone());
        let blank = about(SET, &[("target", " "), ("kind", "Task")]);
        let unknown_kind = about(SET, &[("target", "t1"), ("kind", "Note")]);
        for command in [bare, other_param, blank, unknown_kind.proving("target", p)] {
            assert_eq!(send(&door, "a", command).await, Err(not_shown()));
        }
        let bobs = proof(&o, "b", "Task", "t1").await;
        let command = about(SET, TASK).proving("target", bobs);
        assert_eq!(send(&door, "a", command).await, Err(not_shown()));
        let another = proof(&o, "a", "Task", "t2").await;
        let command = about(SET, TASK).proving("target", another);
        assert_eq!(send(&door, "a", command).await, Err(not_shown()));
        // No owners at all: the same word.
        let (alone, _) = receiver(None);
        let p = proof(&o, "a", "Task", "t1").await;
        let command = about(SET, TASK).proving("target", p);
        assert_eq!(send(&alone, "a", command).await, Err(not_shown()));
        assert!(applied.0.borrow().is_empty());
    });
}

/// A value whose kind argument is empty or missing, and a parameter or kind given twice, are refused - and use nothing.
#[test]
fn no_kind_or_two_of_one_is_not_shown() {
    local(async {
        let o = owner();
        let (door, applied) = receiver(Some(&o));
        let p = proof(&o, "a", "Task", "t1").await;
        for args in [
            &[("target", "t1")][..],
            &[("target", "t1"), ("kind", "")],
            &[("target", "t1"), ("target", "t2"), ("kind", "Task")],
            &[("target", ""), ("target", "t1"), ("kind", "Task")],
            &[("target", "t1"), ("kind", "Task"), ("kind", "Comment")],
        ] {
            let command = about(SET, args).proving("target", p.clone());
            assert_eq!(
                send(&door, "a", command).await,
                Err(not_shown()),
                "{args:?}"
            );
        }
        assert!(applied.0.borrow().is_empty());
        let command = about(SET, TASK).proving("target", p);
        assert_eq!(send(&door, "a", command).await, Ok(()));
        // No value, nothing to see.
        let empty = about(SET, &[("target", ""), ("text", "x")]);
        assert_eq!(send(&door, "a", empty).await, Ok(()));
    });
}

#[test]
fn a_command_the_profile_or_the_rules_refuse_uses_no_proof() {
    local(async {
        let o = owner();
        let (door, applied) = receiver(Some(&o));
        let p = proof(&o, "a", "Task", "t1").await;
        let command = about(SET, TASK).proving("target", p);
        let profile = send(&door, "bot", command.clone()).await;
        assert_eq!(profile.expect_err("the profile").status().code(), 403);
        let rules = send(&door, "a", command.clone().on("secret")).await;
        assert_eq!(rules.expect_err("the rules").kind().key(), "forbidden");
        assert!(applied.0.borrow().is_empty());
        assert_eq!(send(&door, "a", command).await, Ok(()));
    });
}

/// Every parameter passes what uses nothing up before the first redeem.
#[test]
fn nothing_is_redeemed_while_another_parameter_is_incomplete() {
    local(async {
        let o = owner();
        let (door, applied) = receiver(Some(&o));
        let one = proof(&o, "a", "Task", "t1").await;
        let two = proof(&o, "a", "Task", "t2").await;
        let both = [TASK, &[("also", "t2"), ("also_kind", "Task")]].concat();
        let missing = about(TWO, &both).proving("target", one.clone());
        assert_eq!(send(&door, "a", missing.clone()).await, Err(not_shown()));
        let twice = missing
            .clone()
            .proving("also", two.clone())
            .proving("also", two.clone());
        let mut many = missing.clone().proving("also", two.clone());
        for name in ["x", "y", "z"] {
            many = many.proving(name, two.clone());
        }
        for command in [twice, many] {
            let no = send(&door, "a", command).await.expect_err("no");
            assert_eq!(
                (no.kind().key(), no.status().code()),
                ("bad-arguments", 400)
            );
        }
        let own_unseen = [TASK, &[("also", "gone"), ("also_kind", "Comment")]].concat();
        let command = about(TWO, &own_unseen).proving("target", one);
        assert_eq!(send(&door, "a", command).await, Err(not_shown()));
        assert!(applied.0.borrow().is_empty());
        let good = missing.proving("also", two);
        assert_eq!(send(&door, "a", good).await, Ok(()));
    });
}

/// EVERY proof is redeemed: a good first one does not carry a second one that its owner refuses (here: another record's).
#[test]
fn a_second_proof_the_owner_refuses_refuses_the_command() {
    local(async {
        let o = owner();
        let (door, applied) = receiver(Some(&o));
        let one = proof(&o, "a", "Task", "t1").await;
        let other = proof(&o, "a", "Task", "t1").await;
        let both = [TASK, &[("also", "t2"), ("also_kind", "Task")]].concat();
        let command = about(TWO, &both)
            .proving("target", one)
            .proving("also", other);
        assert_eq!(send(&door, "a", command).await, Err(not_shown()));
        assert!(applied.0.borrow().is_empty());
    });
}

async fn run(door: &Guarded<Tasks>, profile: &str) -> Rc<Run> {
    let by = seat(door, "a", None).expect("seat");
    let profile = ProfileRef::named(profile).expect("a name");
    door.ports()
        .start_run(&by, profile, Frame::new("w", "i"), Utc::from_millis(0))
        .await
        .expect("a run")
}

/// An own kind takes the own read door and no proof, also for a run; a run takes no proof of another module.
#[test]
fn an_own_kind_is_read_at_the_own_door() {
    local(async {
        let o = owner();
        let (door, applied) = receiver(Some(&o));
        let own = |record| about(SET, &[("target", record), ("kind", "Comment")]);
        assert_eq!(send(&door, "a", own("t1")).await, Ok(()));
        assert_eq!(send(&door, "a", own("secret")).await, Err(not_shown()));
        assert_eq!(send(&door, "a", own("gone")).await, Err(not_shown()));
        // An own kind without a record form: nobody else is asked, although the owner would vouch.
        let pin = proof(&o, "a", "Pin", "t1").await;
        let command = about(SET, &[("target", "t1"), ("kind", "Pin")]).proving("target", pin);
        assert_eq!(send(&door, "a", command).await, Err(not_shown()));
        assert_eq!(applied.0.borrow().len(), 1);

        let of = run(&door, "full").await;
        let by = door.linked(seat(&door, "a", Some(of)));
        assert!(by.send(own("t1")).await.is_ok());
        let p = proof(&o, "a", "Task", "t1").await;
        let command = about(SET, TASK).proving("target", p.clone());
        assert_eq!(by.send(command.clone()).await, Err(not_shown()));
        assert_eq!(send(&door, "a", command).await, Ok(()), "not used up");
        let blind = run(&door, "blind").await;
        let by = door.linked(seat(&door, "a", Some(blind)));
        assert_eq!(by.send(own("t1")).await, Err(not_shown()), "the profile");
    });
}
