//! What an ANSWER of the door tells: one refusal for a blob that is not shown, a count only for a whole set, no origin of
//! a change the asker does not hear of, no word about struck records, (S-3, S-4, S-5, S-10; the bounded detail of S-8: `guarded_detail.rs`).
//!
//! Pattern: Test (in-process, one `LocalSet` per test), the wire and the linked link where the link has the call: a
//! linked link has `send` and `page`, no `blob`, no `revert`.
#![allow(clippy::field_reassign_with_default, clippy::result_large_err)]

mod guarded_support;
mod reach_support;
mod typed_support;

use crate::typed_support::{key, kind};
use fs_kernel_interfaces::module::RevisionToken;
use std::rc::Rc;

use fs_kernel_interfaces::formsource_capnp::{conflict, form_source};
use fs_kernel_interfaces::module::{Page, PageQuery, Refusal, Value};
use fs_kernel_interfaces::object::{Command, Dispatch};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_way::Caller;
use fs_rpc::{Linked, Problem};
use guarded_support::client::*;
use guarded_support::held::{Held, Shared};
use guarded_support::{CREATE, Notes, Rules, SET};

type Door = Held<Notes>;

fn linked(g: &Door, who: &str) -> Linked<Shared<Notes>> {
    let seat = g.ports().seat(&Caller::made_up(who, None), None);
    g.linked(seat.map(Rc::new))
}

/// Two notes of alice.
async fn two_notes() -> (Door, Rules, form_source::Client, form_source::Client) {
    let (mut g, rules) = notes();
    let (alice, bob) = (connect(&mut g, "alice"), connect(&mut g, "bob"));
    invoke(&alice, CREATE, "", &[("text", "one"), ("secret", "s1")]).await;
    invoke(&alice, CREATE, "", &[("text", "two"), ("secret", "s2")]).await;
    (g, rules, alice, bob)
}

/// The whole problem a caller reads of a refused blob.
async fn blob(c: &form_source::Client, record: &str, field: &str) -> Option<[String; 4]> {
    let mut req = c.blob_request();
    req.get().set_record(record);
    req.get().set_field(field);
    let e = req.send().promise.await.err()?;
    let p = Problem::from_error(&e).expect("a problem");
    Some([p.problem_type, p.title, p.detail, p.status.to_string()])
}

#[test]
fn s3_a_denied_a_hidden_and_an_unknown_blob_answer_the_same() {
    run(async {
        let (g, rules, alice, bob) = two_notes().await;
        g.core().spy.blob_known_only.set(true);
        rules.unreadable.lock().unwrap().push("note-2".into());
        assert_eq!(blob(&alice, "note-1", "secret").await, None, "shown");
        let asked = g.core().spy.blob_asked.get();
        rules.asked.lock().unwrap().clear();
        let denied = blob(&alice, "note-2", "text").await.expect("denied");
        let hidden = blob(&bob, "note-1", "secret").await.expect("hidden");
        let unknown = blob(&alice, "note-9", "text").await.expect("unknown");
        assert_eq!(denied, hidden);
        assert_eq!(denied, unknown);
        assert_eq!(denied[0], "form-source-forbidden");
        assert_eq!(
            (denied[2].as_str(), denied[3].as_str()),
            ("not-shown", "403")
        );
        // Module AND rules are asked every time, whatever the other says.
        assert_eq!(g.core().spy.blob_asked.get(), asked + 3, "module");
        let records_asked: Vec<_> = (rules.asked.lock().unwrap().iter())
            .filter_map(|a| a.record.clone())
            .collect();
        assert_eq!(records_asked, ["note-2", "note-1", "note-9"], "rules");
    });
}

/// A field that is no binary one is `unsupported` for the module: on a denied record that must not tell it is there. A
/// module without any blob says `unsupported` for everything alike.
#[test]
fn s3_unsupported_tells_nothing_of_a_record() {
    run(async {
        let (g, rules, alice, bob) = two_notes().await;
        g.core().spy.blob_known_only.set(true);
        rules.unreadable.lock().unwrap().push("note-2".into());
        let denied = blob(&alice, "note-2", "plain").await.expect("denied");
        let unknown = blob(&alice, "note-9", "plain").await.expect("unknown");
        assert_eq!(denied, unknown);
        assert_eq!(denied[3], "403");
        g.core().spy.no_blobs.set(true);
        let none = [
            blob(&alice, "note-1", "text").await,
            blob(&alice, "note-2", "text").await,
            blob(&bob, "note-1", "secret").await,
            blob(&alice, "note-9", "text").await,
        ]
        .map(|p| p.expect("refused"));
        assert_eq!(none[0][3], "501");
        assert!(none.iter().all(|p| *p == none[0]), "{none:?}");
    });
}

/// Whether the page of `cursor` carries a total and an estimate: over the wire and over the linked link.
async fn counts(g: &Door, c: &form_source::Client, cursor: &str) -> [(bool, bool); 2] {
    let mut req = c.page_request();
    req.get().set_form("notes@1.0.0");
    req.get().init_cursor().set_opaque(cursor.as_bytes());
    let r = req.send().promise.await.expect("a page");
    let wire = r.get().unwrap().get_page().unwrap();
    let page = linked_page(g, cursor).await.expect("a page");
    [
        (wire.get_has_total(), wire.get_has_estimate()),
        (page.total.is_some(), page.estimate.is_some()),
    ]
}

async fn linked_page(g: &Door, cursor: &str) -> Result<Page, Refusal> {
    let mut query = PageQuery::default();
    query.form = "notes@1.0.0".into();
    query.cursor = cursor.into();
    linked(g, "alice").page(&kind("Note"), query).await
}

#[test]
fn s4_a_count_leaves_only_with_the_whole_set() {
    run(async {
        let (g, _, alice, _) = two_notes().await;
        let (yes, no) = ([(true, true); 2], [(false, false); 2]);
        assert_eq!(counts(&g, &alice, "").await, yes, "the whole set");
        g.core().spy.page_size.set(1);
        assert_eq!(counts(&g, &alice, "").await, no, "the set goes on");
        assert_eq!(counts(&g, &alice, "1").await, no, "a later page, the last");
    });
}

#[test]
fn s10_the_refusal_after_struck_pages_says_nothing_of_them() {
    run(async {
        let (g, rules, alice, _) = two_notes().await;
        for _ in 0..68 {
            invoke(&alice, CREATE, "", &[("text", "x"), ("secret", "s")]).await;
        }
        g.core().spy.page_size.set(1);
        (rules.unreadable.lock().unwrap()).extend((1..=69).map(|n| format!("note-{n}")));
        let mut req = alice.page_request();
        req.get().set_form("notes@1.0.0");
        let e = req.send().promise.await.err().expect("refused");
        let wire = Problem::from_error(&e).expect("a problem");
        assert_eq!((wire.status, wire.detail.as_str()), (503, ""));
        let no = linked_page(&g, "").await.expect_err("refused");
        assert_eq!((no.status().code(), no.detail()), (503, ""));
    });
}

/// The four texts of the origin in `by`.
fn origin(c: conflict::Reader<'_>) -> [String; 4] {
    let o = c.get_by().unwrap().get_origin().unwrap();
    [
        o.get_person(),
        o.get_program(),
        o.get_instance(),
        o.get_device(),
    ]
    .map(|t| t.unwrap().to_string().unwrap())
}

/// The origin a conflict tells `who`: at `invokeIf` and over the linked `send`.
async fn told(g: &Door, c: &form_source::Client, who: &str) -> [[String; 4]; 2] {
    let mut req = c.invoke_if_request();
    req.get().set_command(SET);
    req.get().set_record("note-1");
    req.get().set_expect("99");
    let r = req.send().promise.await.expect("answered");
    let wire = origin(r.get().unwrap().get_conflict().unwrap());
    let mut command = Command::new(kind("Note"), "Update", &key(SET));
    command.what.record = Some("note-1".into());
    command.what.expect = RevisionToken::from_wire_text("99");
    command.what.args = vec![Value::new("text", "x")];
    let no = linked(g, who).send(command).await.expect_err("a conflict");
    let o = no.clash().expect("a conflict").by.origin.clone();
    let here = [o.person(), o.program(), o.instance(), o.device()].map(str::to_owned);
    [wire, here]
}

fn other() -> [String; 4] {
    ["urn:uuid:other", "other", "", ""].map(str::to_owned)
}

fn blank() -> [String; 4] {
    ["", "", "", ""].map(str::to_owned)
}

#[test]
fn s5_the_origin_in_a_conflict_needs_both_rights_on_its_record() {
    run(async {
        let (g, rules, alice, bob) = two_notes().await;
        rules.setters.lock().unwrap().push(person(BOB));
        assert_eq!(told(&g, &alice, "alice").await, [other(), other()], "both");
        // Bob may read and change, `change.watch` is the owner's.
        assert_eq!(told(&g, &bob, "bob").await, [blank(), blank()], "no watch");
        // Alice may watch, `form.read` is refused.
        rules.unreadable.lock().unwrap().push("note-1".into());
        assert_eq!(
            told(&g, &alice, "alice").await,
            [blank(), blank()],
            "no read"
        );
    });
}

/// The record that is asked about is the one of `by`, not the one of the call.
#[test]
fn s5_the_record_of_by_decides() {
    run(async {
        let (g, rules, alice, _) = two_notes().await;
        rules.unreadable.lock().unwrap().push("note-2".into());
        g.core().conflict_by.replace(Some("note-2".into()));
        assert_eq!(told(&g, &alice, "alice").await, [blank(), blank()]);
        // A `by` that names no record is heard of by nobody, even where the rules would allow the empty name.
        (rules.owners.lock().unwrap()).insert(String::new(), person(ALICE));
        g.core().conflict_by.replace(Some(String::new()));
        assert_eq!(told(&g, &alice, "alice").await, [blank(), blank()]);
    });
}

#[test]
fn s5_a_conflict_of_revert_is_screened_too() {
    run(async {
        let (g, rules, alice, bob) = two_notes().await;
        g.core().revert_conflict.set(true);
        rules
            .revert_ok
            .store(true, std::sync::atomic::Ordering::SeqCst);
        for (c, expected) in [(&alice, other()), (&bob, blank())] {
            let mut req = c.revert_request();
            req.get().init_change().set_lo(1);
            let r = req.send().promise.await.expect("answered");
            assert_eq!(origin(r.get().unwrap().get_conflict().unwrap()), expected);
        }
    });
}
