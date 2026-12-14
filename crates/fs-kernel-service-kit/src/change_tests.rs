//! Tests of `change.rs`: every part of a `ChangeRef`, `Applied` and the conflict.
//!
//! Pattern: none, tests.

use super::*;
use crate::test_support::{ID, activity};
use fs_kernel_interfaces::object::Keyed as _;

fn seen() -> Seen {
    Seen {
        object: "card-1".to_owned(),
        undoes: None,
    }
}

#[test]
fn a_change_ref_says_what_who_and_when() {
    let c = change_ref(&activity("Update", 3), &seen());
    assert_eq!(c.activity, ID);
    assert_eq!(c.object, "card-1");
    assert_eq!((c.revision.as_str(), c.before.as_str()), ("3", "2"));
    assert_eq!(c.origin, Origin::new("urn:actor", "prog", "inst", "dev"));
    assert_eq!(c.kind, ChangeKind::Update);
    assert_eq!(c.at, Utc::from_millis(1_767_323_045_678));
}

#[test]
fn a_create_has_no_revision_before() {
    let c = change_ref(&activity("Create", 1), &seen());
    assert_eq!((c.kind, c.before.as_str()), (ChangeKind::Create, ""));
}

#[test]
fn the_kinds_and_every_other_one_as_update() {
    for (word, kind) in [
        ("Delete", ChangeKind::Delete),
        ("Undo", ChangeKind::Undo),
        ("Add", ChangeKind::Update),
    ] {
        assert_eq!(change_ref(&activity(word, 2), &seen()).kind, kind, "{word}");
    }
}

#[test]
fn an_undo_names_what_it_took_back() {
    let target = uuid::Uuid::parse_str(ID).expect("uuid");
    let about = Seen {
        undoes: Some(target.as_u128()),
        ..seen()
    };
    let a = activity("Undo", 4);
    let plain = change_ref(&a, &seen());
    assert_eq!(change_ref(&a, &about), plain.undoing(ID));
}

#[test]
fn applied_carries_record_text_and_the_change_if_there_is_a_head() {
    let head = activity("Update", 2);
    let a = applied("card-1", "card-moved", Some(&head), &seen());
    assert_eq!(
        (a.record.as_str(), a.text.as_str()),
        ("card-1", "card-moved")
    );
    assert_eq!(a.change, Some(change_ref(&head, &seen())));
    assert_eq!(applied("", "nothing", None, &seen()).change, None);
}

#[test]
fn a_clash_is_a_409_with_the_last_change_and_the_paths() {
    let by = activity("Update", 5);
    let r = clash(&by, &seen(), &["title".to_owned()]);
    assert_eq!((r.kind().key(), r.status().code()), ("conflict", 409));
    assert_eq!(r.detail(), "the record was changed since it was read");
    let fields = vec![FieldClash::new("title", "", "").on("card-1")];
    let expected = Conflict::new(change_ref(&by, &seen()), fields);
    assert_eq!(r.clash(), Some(&expected));
}
