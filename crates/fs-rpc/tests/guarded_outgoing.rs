//! What LEAVES the door (contract IB-5): `may` holds declared keys only (W-3), every refusal passes
//! `Refusal::or_internal` (W-5) on the wire, over the linked link and at the ports; a module without scopes refuses a
//! scope.
//!
//! Pattern: Test double (Fake: a module that lists a key it never declared and refuses with half-filled values).
#![allow(
    clippy::result_large_err,
    clippy::unused_async_trait_impl,
    clippy::unnecessary_literal_bound
)]

mod filter_support;
mod guarded_support;
mod outgoing_support;
mod reach_support;
mod typed_support;

use crate::typed_support::kind;
use fs_kernel_interfaces::object::Keyed as _;
use std::rc::Rc;

use filter_support::Shelf;
use fs_kernel_interfaces::module::PageQuery;
use fs_kernel_interfaces::object::{Dispatch, Frame};
use fs_kernel_types::Utc;
use fs_kernel_way::Caller;
use fs_rpc::Guarded;
use guarded_support::client::{connect, ports, run, watch_in};
use guarded_support::held::Held;
use outgoing_support::{DO, HALF, Odd, Store, exits, linked_exits, profile, refused_blob};

/// W-3: the module lists, the wrapper strikes what is not declared (also its own words), on the set and per record.
#[test]
fn may_holds_declared_keys_only() {
    run(async {
        let mut g = Guarded::new(Odd::default(), ports());
        let c = connect(&mut g, "alice");
        let mut req = c.page_request();
        req.get().set_form("odd@1.0.0");
        let answer = req.send().promise.await.expect("a page");
        let page = answer.get().expect("results").get_page().expect("a page");
        let words = |list: capnp::text_list::Reader<'_>| -> Vec<String> {
            list.iter()
                .map(|t| t.expect("text").to_string().expect("utf8"))
                .collect()
        };
        assert_eq!(words(page.get_may().expect("may")), [DO], "the set");
        let record = page.get_records().expect("records").get(0);
        assert_eq!(words(record.get_may().expect("may")), [DO], "the record");

        let seat = g.ports().seat(&Caller::made_up("alice", None), None);
        let link = g.linked(seat.map(Rc::new));
        let mut query = PageQuery::default();
        query.form = "odd@1.0.0".into();
        let page = link.page(&kind("Odd"), query).await.expect("a page");
        assert_eq!(page.may, [DO], "the set, linked");
        assert_eq!(page.records[0].may, [DO], "the record, linked");
    });
}

/// W-5: a half-filled refusal of a module leaves every exit as `internal` 500 with nothing of what it carried; a whole
/// one leaves unchanged.
#[test]
fn a_half_filled_refusal_leaves_as_internal() {
    run(async {
        let mut wrong = Vec::new();
        for (kind, status) in HALF {
            let g = Held::new(Odd::default(), ports());
            g.core().bad.set(Some((kind, status)));
            for (exit, left) in exits(&g).await.into_iter().chain(linked_exits(&g).await) {
                if !left.is_bare("internal", 500) {
                    wrong.push(format!("{kind:?}/{status} {exit}: {left:?}"));
                }
            }
        }
        assert_eq!(wrong, Vec::<String>::new());
    });
}

/// W-5, the control: a whole refusal keeps its kind, status, detail and conflict at every exit.
#[test]
fn a_whole_refusal_leaves_unchanged() {
    run(async {
        let g = Held::new(Odd::default(), ports());
        g.core().bad.set(Some(("rejected", 422)));
        let mut wrong = Vec::new();
        for (exit, left) in exits(&g).await.into_iter().chain(linked_exits(&g).await) {
            if !left.is("rejected", 422) {
                wrong.push(format!("{exit}: {left:?}"));
            }
        }
        assert_eq!(wrong, Vec::<String>::new());
    });
}

/// W-5 at the ports a module's own contract asks: what the store of profiles refuses half-filled.
#[test]
fn the_ports_do_not_hand_on_a_half_filled_refusal() {
    run(async {
        let ports = ports().with_permits(Store);
        let at = Utc::from_millis(0);
        let me = Caller::made_up("alice", None);
        let by = ports.seat(&me, None).expect("a seat");
        let first =
            |name: &'static str| ports.start_run(&by, profile(name), Frame::new("w", name), at);
        // The store breaks while the profile of the run itself is read.
        let broken = first("broken").await.expect("a first run");
        let seat = ports.seat(&me, Some(broken)).expect("a seat");
        let no = ports
            .clears_declared(&seat, &outgoing_support::declared(), DO, at)
            .await
            .expect_err("no");
        assert_eq!(
            (no.kind().key(), no.status().code()),
            ("internal", 500),
            "clears"
        );
        // The store breaks while the profile asked for a child is read.
        let starts = first("starts").await.expect("a first run");
        let seat = ports.seat(&me, Some(starts)).expect("a seat");
        let Err(no) = ports
            .start_run(&seat, profile("broken"), Frame::new("w", "child"), at)
            .await
        else {
            panic!("a child of a broken profile");
        };
        assert_eq!(
            (no.kind().key(), no.status().code()),
            ("internal", 500),
            "start"
        );
    });
}

/// A module without `resolve_scope` has no scopes: `changes` and `watch` of one answer `unknown-scope`.
#[test]
fn a_module_without_scopes_refuses_a_scope() {
    run(async {
        let mut g = Guarded::new(Shelf::new(), ports());
        let c = connect(&mut g, "alice");
        let mut req = c.changes_request();
        req.get().set_scope("x");
        let Err(err) = req.send().promise.await else {
            panic!("changes of a scope");
        };
        assert!(
            err.to_string().contains("form-source-unknown-scope"),
            "{err}"
        );
        let (_, _, answer) = watch_in(&c, "x").await;
        assert!(answer.is_err(), "watch of a scope");
        assert_eq!(g.hub().watchers(), 0);
        let (_, _, answer) = watch_in(&c, "").await;
        assert!(answer.is_ok(), "no scope is all");
    });
}

/// S-3: a `blob` the module refuses, whole or half-filled, leaves as `forbidden` `not-shown` with nothing of what it
/// carried.
#[test]
fn a_refusal_of_a_blob_leaves_as_the_one_no() {
    run(async {
        for (kind, status) in HALF.into_iter().chain([("rejected", 422)]) {
            let g = Held::new(Odd::default(), ports());
            g.core().bad.set(Some((kind, status)));
            let text = refused_blob(&g).await;
            assert!(text.contains("form-source-forbidden"), "{text}");
            assert!(text.contains("not-shown"), "{text}");
            assert!(!text.contains("inner-secret"), "{text}");
        }
    });
}

/// 64 bytes, the longest word that leaves.
const LONGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

/// K1: a word that is not plain (`a-z`, `0-9`, `-`, at most 64 bytes) leaves every exit as `internal` 500 with nothing
/// of it, at every status; the longest plain word stays.
#[test]
fn security_a_word_that_is_not_plain_leaves_as_internal() {
    run(async {
        let long = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        assert_eq!((LONGEST.len(), long.len()), (64, 65));
        let mut wrong = Vec::new();
        for (kind, status) in [
            ("inner-secret\nforged line", 403),
            ("inner-secret\n", 422),
            ("Inner-Secret", 404),
            ("inner-secret: at /srv", 409),
            ("inner-secret\n", 500),
            ("inner_secret", 503),
            (long, 422),
        ] {
            let g = Held::new(Odd::default(), ports());
            g.core().bad.set(Some((kind, status)));
            for (exit, left) in exits(&g).await.into_iter().chain(linked_exits(&g).await) {
                let said = format!("{left:?}").to_lowercase();
                if !left.is_bare("internal", 500) || said.contains("secret") || said.contains(long)
                {
                    wrong.push(format!("{kind:?}/{status} {exit}: {left:?}"));
                }
            }
            let text = refused_blob(&g).await.to_lowercase();
            assert!(!text.contains("secret"), "{text}");
        }
        let g = Held::new(Odd::default(), ports());
        g.core().bad.set(Some((LONGEST, 422)));
        for (exit, left) in exits(&g).await.into_iter().chain(linked_exits(&g).await) {
            if !left.is(LONGEST, 422) {
                wrong.push(format!("longest {exit}: {left:?}"));
            }
        }
        assert_eq!(wrong, Vec::<String>::new());
    });
}

/// A server-side refusal (500 and up) leaves every exit with its word and status and nothing else of what the module
/// said, whatever the word.
#[test]
fn security_a_server_side_refusal_leaves_without_detail() {
    run(async {
        let mut wrong = Vec::new();
        for (kind, status) in [
            ("store-broken", 500),
            ("internal", 500),
            ("unsupported", 501),
            ("read-again", 503),
            ("loop", 599),
        ] {
            let g = Held::new(Odd::default(), ports());
            g.core().bad.set(Some((kind, status)));
            // The contract's refusal makes every 500 `internal` (it says nothing of what broke), whatever the word.
            let shown = if status == 500 { "internal" } else { kind };
            for (exit, left) in exits(&g).await.into_iter().chain(linked_exits(&g).await) {
                if !left.is_bare(shown, status) {
                    wrong.push(format!("{kind}/{status} {exit}: {left:?}"));
                }
            }
        }
        assert_eq!(wrong, Vec::<String>::new());
    });
}
