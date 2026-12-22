//! The revision of a record crosses the wire (fs-kernel-interfaces 0.6.12: `RecordView.revision`, capnp `revision @4 :Text`).
//!
//! Pattern: Test (in-process, over the real `Guarded` door). Subject: `write_record` of the door, the one writer of a record.
//! Rule: `Some(token)` is the token text, `None` is the empty text, and the empty text reads back as `None` (fail closed: an
//! old peer that never set the field reads the same).

mod guarded_support;
mod reach_support;
mod typed_support;

use std::cell::RefCell;
use std::rc::Rc;

use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::Actor;
use fs_kernel_interfaces::module::RevisionToken;
use fs_kernel_interfaces::module::fake::{CREATE, OwnerOnlyModule, SET};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_way::Caller;
use fs_rpc::Ports;
use guarded_support::client::{connect, invoke, notes, page, run};
use guarded_support::held::Held;

const OWNER: &str = "urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e01";

/// What a reader of the wire makes of a record's `revision` text: empty = none.
fn revision_of(text: &str) -> Option<RevisionToken> {
    (!text.is_empty()).then(|| RevisionToken::from_wire_text(text).expect("a token"))
}

async fn revisions(c: &form_source::Client) -> Vec<String> {
    let mut req = c.page_request();
    req.get().set_form("notes@1.0.0");
    let r = req.send().promise.await.unwrap();
    let p = r.get().unwrap().get_page().unwrap();
    p.get_records()
        .unwrap()
        .iter()
        .map(|r| r.get_revision().unwrap().to_string().unwrap())
        .collect()
}

/// A module that serves a moving revision: the token is on the wire, and it moves after a write.
#[test]
fn a_served_revision_crosses_the_wire_and_moves_after_a_write() {
    run(async {
        let who = Rc::new(RefCell::new(person(OWNER)));
        let ports = {
            let who = who.clone();
            Ports::new(
                |_: &Caller| Actor::Person,
                move |_: &Caller| Some(who.borrow().clone()),
            )
        };
        let mut g = Held::new(OwnerOnlyModule::new(), ports);
        let c = connect(&mut g, "1000");
        let made = invoke(&c, CREATE, "", &[("text", "one")]).await;
        assert!(!made.failed, "{made:?}");
        let first = revisions(&c).await;
        assert_eq!(first.len(), 1);
        assert_eq!(
            revision_of(&first[0]),
            Some(RevisionToken::from_wire_text("1").expect("a token"))
        );

        let set = invoke(&c, SET, &made.record, &[("text", "two")]).await;
        assert!(!set.failed, "{set:?}");
        let second = revisions(&c).await;
        assert_eq!(
            revision_of(&second[0]),
            Some(RevisionToken::from_wire_text("2").expect("a token"))
        );
        assert_ne!(first, second, "the revision moved with the write");
    });
}

/// A module that serves none: the field is the empty text on the wire, and the empty text reads as `None`.
#[test]
fn a_record_without_a_revision_is_the_empty_text_and_reads_as_none() {
    run(async {
        let (mut g, _rules) = notes();
        let alice = connect(&mut g, "alice");
        invoke(&alice, guarded_support::CREATE, "", &[("text", "one")]).await;
        let r = page(&alice).await;
        let p = r.get().unwrap().get_page().unwrap();
        let rec = p.get_records().unwrap().get(0);
        assert_eq!(rec.get_revision().unwrap().to_str().unwrap(), "");
        assert_eq!(
            revision_of(rec.get_revision().unwrap().to_str().unwrap()),
            None
        );
    });
}

/// The empty text is `None`, a token text is `Some` (the reader's one rule, kept next to the writer's).
#[test]
fn the_empty_text_is_none_and_a_token_text_is_some() {
    assert_eq!(revision_of(""), None);
    assert_eq!(
        revision_of("7"),
        Some(RevisionToken::from_wire_text("7").expect("a token"))
    );
    assert_eq!(
        revision_of("7").map(|t| t.wire().to_owned()).as_deref(),
        Some("7")
    );
}
