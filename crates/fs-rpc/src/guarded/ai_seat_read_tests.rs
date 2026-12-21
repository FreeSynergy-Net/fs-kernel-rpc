//! Rows A8-A13 of the AI seat: what a page shows an AI seat (rules, secrets, raw reads, writes over the door).
//!
//! Pattern: Test double (Fake) - the notes door of `ai_seat_support`; same helpers as `ai_seat_tests`.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use std::rc::Rc;

use fs_kernel_interfaces::module::ChangesQuery;
use fs_kernel_interfaces::owner::fake::person;

use super::ai_seat_support::*;
use super::guarded_support::CREATE;
use super::guarded_support::client::{invoke_if, run};

#[test]
fn a8_a_read_the_rules_refuse_is_not_shown() {
    run(async {
        let host = Host::on();
        let g = notes(host.ports()).await;
        let seat = narrowed(&g).await;
        let conn = g.conn(Some(Rc::new(seat)));
        let page = conn.read_page(query()).await.expect("a page");
        let ids: Vec<&str> = page.records.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["note-1"]);
    });
}

#[test]
fn a9_a_secret_field_is_dropped_and_said_hidden() {
    run(async {
        let host = Host::on();
        let marks = |form: &str, path: &str| form == "notes@1.0.0" && path == "text";
        let g = notes(host.ports().with_secret_marks(marks)).await;
        let seat = narrowed(&g).await;
        let page = g
            .conn(Some(Rc::new(seat)))
            .read_page(query())
            .await
            .expect("a page");
        let record = page.records.first().expect("a record");
        assert!(record.values.iter().all(|v| v.path != "text"), "{record:?}");
        assert!(record.hidden.iter().any(|h| h.path == "text"), "{record:?}");
    });
}

#[test]
fn a10_no_marks_wired_drops_every_value_of_an_ai_seat() {
    run(async {
        let host = Host::on();
        let g = notes(host.ports()).await;
        let seat = narrowed(&g).await;
        let page = g
            .conn(Some(Rc::new(seat)))
            .read_page(query())
            .await
            .expect("a page");
        assert!(page.records.iter().all(|r| r.values.is_empty()));
    });
}

#[test]
fn a11_the_raw_reads_other_than_a_word_are_refused() {
    run(async {
        let host = Host::on();
        let g = notes(host.ports()).await;
        let seat = narrowed(&g).await;
        let conn = g.conn(Some(Rc::new(seat)));
        let no = conn.read_blob("note-1", "text").await.expect_err("refused");
        assert_eq!(no.detail(), "ai-read-only");
        let no = conn
            .changes(ChangesQuery::default())
            .await
            .expect_err("refused");
        assert_eq!(no.detail(), "ai-read-only");
    });
}

#[test]
fn a12_a_write_over_the_wire_door_never_reaches_the_module() {
    run(async {
        let host = Host::on();
        let g = notes(host.ports()).await;
        let seat = narrowed(&g).await;
        let client = g.connect_seat(Some(Rc::new(seat)));
        let before = g.core().applied.borrow().len();
        let made = invoke_if(&client, CREATE, "", &[("text", "x")], "").await;
        assert!(made.failed, "{made:?}");
        let changed = invoke_if(&client, "note.set", "note-1", &[("text", "x")], "").await;
        assert!(changed.failed, "{changed:?}");
        assert_eq!(g.core().applied.borrow().len(), before);
    });
}

#[test]
fn a13_for_the_same_person_an_ai_seat_sees_what_the_persons_own_seat_sees() {
    use super::guarded_support::client::BOB;
    run(async {
        let host = Host::on();
        // No field is secret here: only the rules of the module decide what is hidden.
        let g = notes(host.ports().with_secret_marks(|_: &str, _: &str| false)).await;
        // `note-2` belongs to somebody else: its secret is hidden from the person, so from the AI seat too.
        g.core()
            .rules
            .owners
            .lock()
            .unwrap()
            .insert("note-2".to_owned(), person(BOB));
        g.core().rules.unreadable.lock().unwrap().clear();
        let shown = |page: fs_kernel_interfaces::module::Page| -> Vec<(String, Vec<String>)> {
            page.records
                .iter()
                .map(|r| {
                    (
                        r.id.clone(),
                        r.values.iter().map(|v| v.path.clone()).collect(),
                    )
                })
                .collect()
        };
        let own = g.ports().seat(&caller(), None).expect("a person seat");
        let mine = shown(
            g.conn(Some(Rc::new(own)))
                .read_page(query())
                .await
                .expect("page"),
        );
        let seat = narrowed(&g).await;
        let ai = shown(
            g.conn(Some(Rc::new(seat)))
                .read_page(query())
                .await
                .expect("page"),
        );
        assert_eq!(ai, mine);
        // The person's own note shows its secret, the other one does not: the test sees both sides.
        assert!(mine[0].1.iter().any(|p| p == "secret"), "{mine:?}");
        assert!(mine[1].1.iter().all(|p| p != "secret"), "{mine:?}");
    });
}
