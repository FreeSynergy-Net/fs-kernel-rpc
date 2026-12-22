//! The golden wire capture (slice 0 of 0.15.0): the exact bytes of the handshake, a read call, a write call, the refusals and
//! `narrowToAi`, against files that are checked in (`tests/golden/*.hex`). A rename, a clock, a way or the Instances port must not
//! change one byte of them.
//!
//! Pattern: Test (Golden master over an in-process stream, one `LocalSet` per test); see `golden_support` for how it is made.
#![allow(
    clippy::cast_possible_truncation,
    dead_code,
    clippy::field_reassign_with_default,
    clippy::unused_async_trait_impl,
    clippy::unnecessary_literal_bound
)]

mod filter_support;
mod golden_support;
mod guarded_support;
mod reach_support;
mod typed_support;

use std::cell::Cell;
use std::rc::Rc;

use filter_support::{OWNER, SHELF, Shelf};
use fs_kernel_interfaces::decision::Ruling;
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::Actor;
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_way::Caller;
use fs_rpc::handled::ReadForms;
use fs_rpc::{AiReaderProfile, Guarded, NoPermits, PerConnection, Ports, Shipped};
use golden_support::{Wire, over_wire};
use guarded_support::client::run;
use guarded_support::held::Held;
use guarded_support::{CREATE, Notes, Rules, UNLISTED};

const AI: &str = "claude-strategy";

/// The notes door: the person `alice` and `bob`; a connection as `who`.
fn notes(who: &str) -> Wire {
    let mut g = Held::new(
        Notes::new(Rules::default()),
        guarded_support::client::ports(),
    );
    over_wire(g.bootstrap(&Caller::made_up(who, None)))
}

/// The shelf door, one person; the allow list of the AI seat is `shelf.list`. `stop` is the STOP KI of the host.
fn shelf(stop: Rc<Cell<bool>>) -> Wire {
    let ports = Ports::new(|_: &Caller| Actor::Person, |_: &Caller| Some(person(OWNER)))
        .with_permits(Shipped(
            NoPermits,
            AiReaderProfile::from_lines("shelf.list\n").expect("a list"),
        ))
        .with_ai_switch(|| true)
        .with_stop_ki(move || stop.get());
    let mut g = Guarded::new(Shelf::new(), ports).readable("Item", &ReadForms::new(SHELF, SHELF));
    over_wire(g.bootstrap(&Caller::made_up("owner", None)))
}

async fn narrow(from: &form_source::Client, name: &str) -> capnp::Result<form_source::Client> {
    let mut req = from.narrow_to_ai_request();
    req.get().set_name(name);
    req.send().promise.await?.get()?.get_client()
}

/// One `page` call of the shelf, the answer dropped.
async fn page(c: &form_source::Client, limit: u32, filter: Option<(&str, &str)>) -> bool {
    let mut req = c.page_request();
    req.get().set_form(SHELF);
    req.get().set_limit(limit);
    if let Some((field, value)) = filter {
        let mut spec = req.get().init_where();
        spec.set_kind("is");
        let mut args = spec.init_args(2);
        args.reborrow().get(0).set_path("field");
        args.reborrow().get(0).set_text(field);
        args.reborrow().get(1).set_path("value");
        args.reborrow().get(1).set_text(value);
    }
    req.send().promise.await.is_ok()
}

/// One `invokeIf`, the answer (a refusal travels inside it) dropped.
async fn invoke_if(c: &form_source::Client, command: &str, record: &str, args: &[(&str, &str)]) {
    let mut req = c.invoke_if_request();
    req.get().set_command(command);
    req.get().set_record(record);
    req.get().set_expect("");
    guarded_support::client::args(&mut req, args);
    let _ = req.send().promise.await;
}

/// (a) The bootstrap and the first call of a connection.
#[test]
fn golden_handshake() {
    run(async {
        let wire = notes("alice");
        let hello = wire.client.hello_request().send().promise.await;
        assert!(hello.is_ok());
        drop(hello);
        wire.matches_golden("handshake").await;
    });
}

/// (b) One read call and its answer.
#[test]
fn golden_read_call() {
    run(async {
        let wire = shelf(Rc::new(Cell::new(false)));
        assert!(page(&wire.client, 2, None).await);
        wire.matches_golden("read_call").await;
    });
}

/// (b) One write call (`invokeIf`) and its answer.
#[test]
fn golden_write_call() {
    run(async {
        let wire = notes("alice");
        invoke_if(&wire.client, CREATE, "", &[("text", "hello")]).await;
        wire.matches_golden("write_call").await;
    });
}

/// (d) The answer of `narrowToAi`.
#[test]
fn golden_narrow_to_ai() {
    run(async {
        let wire = shelf(Rc::new(Cell::new(false)));
        narrow(&wire.client, AI).await.expect("narrowed");
        wire.matches_golden("narrow_to_ai").await;
    });
}

/// (c) Refusal `forbidden` `denied`: the rules of a known record answer nothing (a ruling without a say), the door's own reason.
#[test]
fn golden_refusal_forbidden_denied() {
    run(async {
        let rules = Rules::default();
        *rules.ruling.lock().unwrap() = Some(Ruling::Nothing);
        let mut g = Held::new(Notes::new(rules), guarded_support::client::ports());
        let wire = over_wire(g.bootstrap(&Caller::made_up("alice", None)));
        invoke_if(&wire.client, UNLISTED, "r1", &[]).await;
        wire.matches_refusal("refusal_forbidden_denied", "denied")
            .await;
    });
}

/// (c) Refusal `forbidden` `unknown-record`: the rules know no owner of the record.
#[test]
fn golden_refusal_forbidden_unknown_record() {
    run(async {
        let wire = notes("alice");
        invoke_if(&wire.client, UNLISTED, "r1", &[]).await;
        wire.matches_refusal("refusal_forbidden_unknown_record", "unknown-record")
            .await;
    });
}

/// (c) Refusal `forbidden` `no-person`: the system knows no person for the caller.
#[test]
fn golden_refusal_forbidden_no_person() {
    run(async {
        let wire = notes("carol");
        invoke_if(&wire.client, CREATE, "", &[("text", "x")]).await;
        wire.matches_refusal("refusal_forbidden_no_person", "no-person")
            .await;
    });
}

/// (c) Refusal `unknown-command` (404): a key the module does not declare.
#[test]
fn golden_refusal_unknown_command() {
    run(async {
        let wire = notes("alice");
        invoke_if(&wire.client, "note.nowhere", "", &[]).await;
        wire.matches_refusal("refusal_unknown_command", "Unknown command note nowhere")
            .await;
    });
}

/// (c) Refusal `bad-arguments`: a name that is no name of an AI.
#[test]
fn golden_refusal_bad_arguments() {
    run(async {
        let wire = shelf(Rc::new(Cell::new(false)));
        assert!(narrow(&wire.client, "a/b").await.is_err());
        wire.matches_refusal("refusal_bad_arguments", "not the name of an AI")
            .await;
    });
}

/// (c) Refusal `forbidden` `not-narrowed`: STOP KI is pulled, the seat is not narrowed.
#[test]
fn golden_refusal_forbidden_not_narrowed() {
    run(async {
        let wire = shelf(Rc::new(Cell::new(true)));
        assert!(narrow(&wire.client, AI).await.is_err());
        wire.matches_refusal("refusal_forbidden_not_narrowed", "not-narrowed")
            .await;
    });
}

/// (c) Refusal `forbidden` `hidden-field`: an AI seat filters by a field hidden from it.
#[test]
fn golden_refusal_forbidden_hidden_field() {
    run(async {
        let wire = shelf(Rc::new(Cell::new(false)));
        let narrowed = narrow(&wire.client, AI).await.expect("narrowed");
        assert!(!page(&narrowed, 2, Some(("secret", "s3"))).await);
        wire.matches_refusal("refusal_forbidden_hidden_field", "hidden-field")
            .await;
    });
}

/// (c) Refusal `forbidden` `ai-read-only`: an AI seat sends a write word of a notes door.
#[test]
fn golden_refusal_forbidden_ai_read_only() {
    run(async {
        let ports = guarded_support::client::ports()
            .with_permits(Shipped(
                NoPermits,
                AiReaderProfile::from_lines("note.list\n").expect("a list"),
            ))
            .with_ai_switch(|| true)
            .with_stop_ki(|| false);
        let mut g = Held::new(Notes::new(Rules::default()), ports);
        let wire = over_wire(g.bootstrap(&Caller::made_up("alice", None)));
        let narrowed = narrow(&wire.client, AI).await.expect("narrowed");
        invoke_if(&narrowed, CREATE, "", &[("text", "x")]).await;
        wire.matches_refusal("refusal_forbidden_ai_read_only", "ai-read-only")
            .await;
    });
}

/// The takeover ask does not exist yet.
/// Written when the Instances port lands (slice C).
#[test]
#[ignore = "written when the Instances port lands (slice C)"]
fn golden_takeover_ask() {}
