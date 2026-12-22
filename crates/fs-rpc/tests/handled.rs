//! The generic core behind `Guarded` (rows H1-H7, H9, D5, D6, and the revert of a command for people only).
//!
//! Pattern: Test double (Fake + Spy) - `Tiny` counts its units and keeps every stamp its handlers saw; the calls go through
//! the capability of a connection, as a program's do.
#![allow(
    clippy::unused_async_trait_impl,
    clippy::unnecessary_literal_bound,
    clippy::result_large_err
)]

mod guarded_blob_support;
mod guarded_support;
mod handled_support;
mod reach_support;
mod typed_support;

use crate::typed_support::{facts, key, keys, kind};
use fs_kernel_interfaces::module::RevisionToken;
use fs_kernel_interfaces::object::Keyed as _;
use fs_kernel_types::CheckedName as _;
use std::rc::Rc;

use fs_kernel_interfaces::module::{Actor, Declaration, ModuleCore};
use fs_kernel_interfaces::object::Reply;
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_types::Utc;
use fs_kernel_way::Caller;
use fs_rpc::handled::Handled;
use fs_rpc::{Guarded, Ports, REVERT_COMMAND};
use guarded_support::client::{connect, invoke_if, run};
use handled_support::*;

/// H1 + H2 + H4: an undeclared key is `unknown-command` 404 and makes no unit; one command makes exactly one.
#[test]
fn an_unknown_command_makes_no_unit_and_a_known_one_makes_one() {
    run(async {
        let (spy, mut g) = world(Actor::Person);
        let c = connect(&mut g, "alice");
        let no = invoke_if(&c, "note.nowhere", "", &[], "").await;
        assert_eq!(
            (no.status, no.kind.as_str()),
            (404, "form-source-unknown-command")
        );
        assert_eq!(spy.ran(), (0, 0));
        assert!(!invoke_if(&c, CREATE, "", &[], "").await.failed);
        assert_eq!(spy.ran(), (1, 1));
    });
}

/// H3: the handler's stamp is the context of the connection, the invocation as sent, the kind and activity of the
/// declaration, the instant the rules were asked for, and an empty trail for a person's own connection.
#[test]
fn the_stamp_is_the_connection_the_invocation_and_the_declaration() {
    run(async {
        let (spy, mut g) = world(Actor::Person);
        let c = connect(&mut g, "alice");
        assert!(
            !invoke_if(&c, CREATE, "r1", &[("text", "hi")], "7")
                .await
                .failed
        );
        let sent = spy.seen.borrow()[0].clone();
        let (who, command) = (sent.who(), sent.command());
        assert_eq!(*who.person(), person(OWNER));
        assert_eq!(who.actor(), Actor::Person);
        assert!(who.run().is_none() && who.link().living());
        assert_eq!(
            (command.kind.as_str(), command.activity.as_str()),
            ("Note", "Create")
        );
        assert_eq!(command.what.command, CREATE);
        assert_eq!(command.what.record.as_deref(), Some("r1"));
        assert_eq!(
            command.what.expect.as_ref().map(RevisionToken::wire),
            Some("7")
        );
        assert_eq!(command.what.args.len(), 1);
        assert_eq!(command.what.args[0].text, "hi");
        assert!(command.trail.frames().is_empty() && command.proofs.is_empty());
        assert_eq!(spy.asked.lock().unwrap()[0], (CREATE.to_owned(), sent.at()));
    });
}

/// H5: a command the rules refuse reaches neither `unit()` nor a handler.
#[test]
fn a_refused_command_makes_no_unit() {
    run(async {
        let (spy, mut g) = world(Actor::Person);
        let c = connect(&mut g, "alice");
        assert_eq!(invoke_if(&c, CREATE, "no", &[], "").await.status, 403);
        assert_eq!(spy.ran(), (0, 0));
    });
}

/// H9 (re-read: the bridge is gone, the core stamps nothing): a connection without a known person gets no stamp and no unit.
#[test]
fn a_connection_without_a_person_reaches_no_stamp_and_no_unit() {
    run(async {
        let (spy, mut g) = world(Actor::Person);
        let c = connect(&mut g, "nobody");
        assert_eq!(invoke_if(&c, CREATE, "", &[], "").await.status, 403);
        assert_eq!(spy.ran(), (0, 0));
        assert!(spy.asked.lock().unwrap().is_empty());
    });
}

/// D6 + H6: a `Handled` whose declared keys and handler keys differ is not built, in either direction.
#[test]
fn a_handled_whose_two_sets_differ_is_not_built() {
    let spy = Rc::new(Spy::default());
    for (handled, named) in [
        (&[CREATE][..], SEAL),
        (&[CREATE, SEAL, "note.ghost"][..], "note.ghost"),
    ] {
        let no = Handled::new(Tiny::new(&spy, handled))
            .err()
            .expect("not built");
        assert_eq!(
            (no.kind().key(), no.status().code()),
            ("bad-arguments", 400)
        );
        assert!(no.detail().contains(named), "{}", no.detail());
    }
}

/// D5 (a row of the contract, read here): an incomplete declaration is refused as a whole.
#[test]
fn an_incomplete_declaration_is_refused() {
    let whole = facts(CREATE, "Note", "Create");
    for broken in [
        // An empty kind or an empty command key cannot be built any more (they are checked names); the rest can.
        facts(SEAL, "Note", ""),
        facts(CREATE, "Note", "Create"),
        facts(SEAL, "Note", "Read").reading("lst"),
    ] {
        assert!(Declaration::of(vec![whole.clone(), broken]).is_err());
    }
}

/// The core does not repeat a key it has no handler for: only a hand-made stamp can bring one (a key is a checked name now, so no hostile text can; the gate on
/// `stamped_by_connection`), and no unit is made for it.
#[test]
fn a_stamp_without_a_handler_makes_no_unit_and_echoes_nothing() {
    run(async {
        let (spy, g) = world(Actor::Person);
        let seat = g
            .ports()
            .seat(&Caller::made_up("alice", None), None)
            .expect("seat");
        let by_hand =
            fs_kernel_interfaces::object::Command::new(kind("Note"), "Create", &key("note.secret"))
                .stamped_by_connection(seat.context(), Utc::from_millis(1));
        let no = g.core().apply(&by_hand).await.expect_err("no handler");
        assert_eq!((no.status().code(), no.detail()), (404, "no handler"));
        assert_eq!(spy.ran(), (0, 0));
    });
}

async fn revert(c: &fs_kernel_interfaces::formsource_capnp::form_source::Client) -> (bool, u16) {
    let mut req = c.revert_request();
    let id = uuid::Uuid::parse_str(CHANGE).unwrap().as_u128();
    let mut u = req.get().init_change();
    u.set_hi(u64::try_from(id >> 64).unwrap());
    u.set_lo(u64::try_from(id & u128::from(u64::MAX)).unwrap());
    let r = req.send().promise.await.unwrap();
    let a = r.get().unwrap();
    (a.get_failed(), a.get_problem().unwrap().get_status())
}

/// Revert of a people-only command: a person may, a run of that person may not (`human-only`, said by the wrapper through
/// the declaration of the module), a bot neither; `at` reaches the module as the rules were asked.
#[test]
fn a_people_only_command_is_not_taken_back_by_a_bot_or_a_run() {
    use fs_kernel_interfaces::object::{Budget, Frame, Permit, ProfileRef, SECONDS, STEPS};

    struct Lists;
    impl fs_kernel_interfaces::object::Permits for Lists {
        fn permit<'a>(&'a self, _: &'a ProfileRef) -> Reply<'a, Permit> {
            let permit = Permit::of(
                keys([REVERT_COMMAND]),
                Vec::new(),
                Budget::of([(STEPS, 10), (SECONDS, 3600)]),
            );
            Box::pin(std::future::ready(Ok(permit.expect("a permit"))))
        }
    }

    run(async {
        let (spy, mut g) = world(Actor::Person);
        let c = connect(&mut g, "alice");
        assert!(!revert(&c).await.0);
        let asked = spy.asked.lock().unwrap()[0].clone();
        assert_eq!(asked.0, REVERT_COMMAND);
        assert_eq!(*spy.reverted_at.borrow(), [asked.1]);

        let spy = Rc::new(Spy::default());
        let core = Handled::new(Tiny::new(&spy, &[CREATE, SEAL])).expect("built");
        let ports = Ports::new(|_: &Caller| Actor::Person, |_: &Caller| Some(person(OWNER)))
            .with_permits(Lists);
        let g = Guarded::new(core, ports);
        let by = g
            .ports()
            .seat(&Caller::made_up("a", None), None)
            .expect("seat");
        let started = g
            .ports()
            .start_run(
                &by,
                ProfileRef::named("any").expect("a name"),
                Frame::new("w", "i"),
                Utc::from_millis(0),
            )
            .await
            .expect("started");
        let of_run = g.connect_run(&Caller::made_up("a", None), &started);
        assert_eq!(revert(&of_run).await, (true, 403));
        let rules_asked = spy.asked.lock().unwrap().len();
        assert_eq!(rules_asked, 1, "the rules let the run through");
        assert!(spy.reverted_at.borrow().is_empty());

        let (spy, mut g) = world(Actor::Bot);
        let bot = connect(&mut g, "alice");
        assert_eq!(revert(&bot).await, (true, 403));
        assert!(spy.reverted_at.borrow().is_empty());
    });
}

/// MK-2: behind `OwnerService` the OS user of the service is a person acting for the owner; any other caller is a bot
/// with that person and reaches no unit.
#[test]
fn an_owner_service_makes_a_person_of_its_own_os_user_only() {
    use capnp::capability::FromClientHook;
    use fs_rpc::{OwnerService, PerConnection, own_user_id};
    run(async {
        let spy = Rc::new(Spy::default());
        let core = Handled::new(Tiny::new(&spy, &[CREATE, SEAL])).expect("the two sets are equal");
        let mut service = OwnerService::new(core, person(OWNER));
        let me = own_user_id().expect("the system says who runs the test");
        let mut ask = |id: &str| -> fs_kernel_interfaces::formsource_capnp::form_source::Client {
            FromClientHook::new(service.bootstrap(&Caller::made_up(id, None)).hook)
        };
        for stranger in [format!("{me}0"), "in-process".to_owned(), String::new()] {
            let no = invoke_if(&ask(&stranger), CREATE, "", &[], "").await;
            assert_eq!((no.failed, no.status), (true, 403), "{stranger:?}");
        }
        assert_eq!(spy.ran(), (0, 0));
        assert!(!invoke_if(&ask(&me), SEAL, "", &[], "").await.failed);
        let seen = spy.seen.borrow();
        let who = seen[0].who();
        assert_eq!((who.actor(), who.person()), (Actor::Person, &person(OWNER)));
    });
}

/// A Parts without the byte hook refuses `invokeWithBlob` as `unsupported` (the default), after the gate and without a read.
#[test]
fn parts_without_the_hook_refuse_bytes_by_default() {
    use fs_rpc::BlobLimits;
    run(async {
        let (spy, g) = world(Actor::Person);
        let mut g = g.with_blob_limits(
            BlobLimits::new(16, std::time::Duration::from_secs(5)).expect("limits"),
        );
        let c = connect(&mut g, "alice");
        let (served, asked) = guarded_blob_support::Served::of(b"abc");
        let out = guarded_blob_support::send(&c, CREATE, served).await;
        assert!(out.failed && out.status == 501, "{out:?}");
        assert_eq!((asked.sizes.get(), asked.reads.get()), (0, 0));
        assert_eq!(spy.ran(), (0, 0));
    });
}
