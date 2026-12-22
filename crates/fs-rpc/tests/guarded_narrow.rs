//! `narrowToAi` over the wire: the rows NA1-NA5 of the conformance kit against a real `Guarded`, and the rows of the door itself
//! (the refusals, the filter that names a hidden field, STOP KI over a narrowed connection).
//!
//! Pattern: Test (in-process, one `LocalSet` per test); the fixture opts in with `narrowing()`.
//! Action: an AI seat reads a form through the read word of its kind (`shelf.list`), never through `form.read`.
#![allow(
    clippy::cast_possible_truncation,
    dead_code,
    clippy::unused_async_trait_impl,
    clippy::unnecessary_literal_bound
)]

mod filter_support;
mod guarded_support;
mod guarded_where_ask;
mod reach_support;
mod typed_support;

use std::cell::Cell;
use std::rc::Rc;

use capnp::capability::FromClientHook;
use filter_support::{OWNER, SHELF, Shelf, is};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::Actor;
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_module::conformance::run_conformance;
use fs_kernel_module::{DeclaredCommand, DeclaredForm, FormSourceFixture, NarrowCase, Sample};
use fs_kernel_way::Caller;
use fs_rpc::handled::ReadForms;
use fs_rpc::{AiReaderProfile, Guarded, NoPermits, PerConnection, Ports, Shipped};
use guarded_support::client::run;
use guarded_support::starting;
use guarded_where_ask::page;

const PLAIN: &str = "plain@1.0.0";
const AI: &str = "claude-strategy";
const OTHER: &str = "claude-other";
const BAD: &str = "form-source-bad-arguments";
const FORBIDDEN: &str = "form-source-forbidden";

/// The switch and STOP KI of the host.
struct Host {
    on: Rc<Cell<bool>>,
    stop: Rc<Cell<bool>>,
}

/// One door over the shelf, one person, the allow list `form.read`; a connection of that person.
fn door() -> (Host, form_source::Client) {
    door_listing("shelf.list\n")
}

/// [`door`] with the allow list of `seat.ai.reader` set by `list`.
fn door_listing(list: &str) -> (Host, form_source::Client) {
    let host = Host {
        on: Rc::new(Cell::new(true)),
        stop: Rc::new(Cell::new(false)),
    };
    let (on, stop) = (host.on.clone(), host.stop.clone());
    let ports = Ports::new(|_: &Caller| Actor::Person, |_: &Caller| Some(person(OWNER)))
        .with_permits(Shipped(
            NoPermits,
            AiReaderProfile::from_lines(list).expect("a list"),
        ))
        .with_ai_switch(move || on.get())
        .with_stop_ki(move || stop.get());
    let mut g = Guarded::new(Shelf::new(), ports).readable("Item", &ReadForms::new(SHELF, SHELF));
    let client = FromClientHook::new(g.bootstrap(&Caller::made_up("owner", None)).hook);
    (host, client)
}

async fn narrow(from: &form_source::Client, name: &str) -> capnp::Result<form_source::Client> {
    let mut req = from.narrow_to_ai_request();
    req.get().set_name(name);
    req.send().promise.await?.get()?.get_client()
}

/// Only its narrowing part says something; every other row of the suite is not looked at here.
struct Narrowing(form_source::Client);

impl FormSourceFixture for Narrowing {
    fn client(&self) -> form_source::Client {
        self.0.clone()
    }
    fn level(&self) -> u32 {
        3
    }
    fn forms(&self) -> Vec<DeclaredForm> {
        Vec::new()
    }
    fn commands(&self) -> Vec<DeclaredCommand> {
        Vec::new()
    }
    fn samples(&self) -> Vec<Sample> {
        Vec::new()
    }
    fn narrowing(&self) -> Option<NarrowCase> {
        Some(NarrowCase::new(AI, OTHER, SHELF))
    }
}

#[test]
fn na1_to_na5_of_the_kit_pass_over_guarded() {
    run(async {
        let (_, wide) = door();
        let report = run_conformance(&Narrowing(wide)).await;
        assert!(
            starting(report.failures(), "NA").is_empty(),
            "{:?}",
            report.failures()
        );
        assert!(
            starting(report.skipped(), "NA").is_empty(),
            "{:?}",
            report.skipped()
        );
    });
}

#[test]
fn a_name_that_is_no_ai_name_is_bad_arguments() {
    run(async {
        let (_, wide) = door();
        for name in ["", "two words", "a/b"] {
            let no = narrow(&wide, name).await.err().expect("refused");
            let problem = fs_rpc::Problem::from_error(&no).expect("a problem");
            assert_eq!(problem.problem_type, BAD, "{name:?}");
        }
    });
}

#[test]
fn the_switch_off_or_stop_ki_pulled_refuses_the_narrowing_and_ends_a_narrowed_connection() {
    run(async {
        let (host, wide) = door();
        let narrowed = narrow(&wide, AI).await.expect("narrowed");
        assert!(page(&narrowed, SHELF, None, 5, b"").await.is_ok());
        host.stop.set(true);
        assert_eq!(
            page(&narrowed, SHELF, None, 5, b"").await.err().as_deref(),
            Some(FORBIDDEN)
        );
        let no = narrow(&wide, AI).await.err().expect("refused");
        assert_eq!(
            fs_rpc::Problem::from_error(&no)
                .expect("problem")
                .problem_type,
            FORBIDDEN
        );
        host.stop.set(false);
        host.on.set(false);
        assert_eq!(
            page(&narrowed, SHELF, None, 5, b"").await.err().as_deref(),
            Some(FORBIDDEN)
        );
    });
}

#[test]
fn k3_a_bot_filtering_by_a_hidden_field_is_refused_and_a_person_may() {
    run(async {
        let (_, wide) = door();
        let narrowed = narrow(&wide, AI).await.expect("narrowed");
        let secret = is("secret", "s3");
        let no = page(&narrowed, SHELF, Some(&secret), 5, b"").await;
        assert_eq!(
            no.err().as_deref(),
            Some(FORBIDDEN),
            "a bot may not filter by a hidden field"
        );
        let title = is("title", "t3");
        let ok = page(&narrowed, SHELF, Some(&title), 5, b"")
            .await
            .expect("a page");
        // No marks wired: the AI seat is shown no value, so the leaf has no fact and keeps nothing - but the call is not refused.
        assert!(ok.ids().is_empty(), "{ok:?}");
        let person = page(&wide, SHELF, Some(&secret), 5, b"")
            .await
            .expect("a page");
        assert_eq!(person.ids(), ["r0003"]);
    });
}

#[test]
fn a_page_of_an_ai_seat_shows_no_secret_value() {
    run(async {
        let (_, wide) = door();
        let narrowed = narrow(&wide, AI).await.expect("narrowed");
        let got = page(&narrowed, SHELF, None, 5, b"").await.expect("a page");
        // No marks wired: every field is secret to an AI seat; the struck record is not there either.
        assert!(got.records.iter().all(|r| r.1.is_empty()), "{got:?}");
        assert!(!got.ids().contains(&"r0001"), "{got:?}");
    });
}

#[test]
fn m1_an_ai_pages_the_form_of_a_listed_kind_and_is_refused_on_a_form_of_no_readable_kind() {
    run(async {
        // Only `shelf.list` is listed: no `form.read`, and the first row passes all the same.
        let (_, wide) = door();
        let narrowed = narrow(&wide, AI).await.expect("narrowed");
        assert!(page(&narrowed, SHELF, None, 5, b"").await.is_ok());
        let no = page(&narrowed, PLAIN, None, 5, b"").await;
        assert_eq!(
            no.err().as_deref(),
            Some(FORBIDDEN),
            "a form of no readable kind"
        );
        // The person on the same door reads both.
        assert!(page(&wide, PLAIN, None, 5, b"").await.is_ok());
    });
}

#[test]
fn m1_form_read_listed_without_the_read_word_of_the_kind_does_not_clear_the_page() {
    run(async {
        let (_, wide) = door_listing("form.read\n");
        let narrowed = narrow(&wide, AI).await.expect("narrowed");
        let no = page(&narrowed, SHELF, None, 5, b"").await;
        assert_eq!(no.err().as_deref(), Some(FORBIDDEN));
        // The read word of another kind would not do either: the word must be the kind's own.
        let (_, wide) = door_listing("shelf.get\n");
        let narrowed = narrow(&wide, AI).await.expect("narrowed");
        assert_eq!(
            page(&narrowed, SHELF, None, 5, b"").await.err().as_deref(),
            Some(FORBIDDEN)
        );
    });
}
