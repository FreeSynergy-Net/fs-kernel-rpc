//! The kit rows of the word `clone`: owned, hidden, trashed and foreign parts.
//! Pattern: Conformance kit - every row runs the word as an implementor of the host would, on the in-memory unit.
#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

mod support;
mod words_support;

use support::*;
use words_support::*;

use fs_record_words::{MemoryUnit, ResolvedKind};

#[test]
fn a_part_hidden_as_not_there_refuses_the_whole_clone() {
    let (kind, unit) = (shared(), unit_with_source());
    unit.hide("urn:memory:p2"); // `get` says `None`: it must not be dropped from the copy
    let before = unit.live();
    assert_eq!(
        clone_of(&kind, &unit).expect_err("refused").status().code(),
        403
    );
    assert_eq!(unit.live(), before, "nothing is copied");
}

#[test]
fn owned_parts_are_copied_with_new_ids_and_references_stay() {
    let (kind, unit) = (shared(), unit_with_source());
    let made = clone_of(&kind, &unit).expect("a clone");
    let copy = stored(&unit, &made.record).unwrap();
    assert_eq!(copy.fields["steps"].len(), 2);
    assert!(
        copy.fields["steps"]
            .iter()
            .all(|id| !id.starts_with("urn:memory:p")),
        "new ids"
    );
    assert_eq!(
        stored(&unit, &copy.fields["steps"][0]).unwrap().fields["title"],
        ["Step one"]
    );
    assert_eq!(
        copy.fields["related"],
        ["urn:memory:other"],
        "a reference is not followed"
    );
}

#[test]
fn a_part_that_has_parts_refuses_the_whole_clone_with_clone_deep_part() {
    let (kind, unit) = (shared(), unit_with_source());
    unit.seed("urn:memory:deep", f(&[("title", &["Detail"])]));
    unit.seed(
        "urn:memory:p1",
        f(&[("title", &["Step one"]), ("steps", &["urn:memory:deep"])]),
    );
    let before = unit.live();
    let err = clone_of(&kind, &unit).expect_err("refused, not a partial copy");
    assert_eq!(err.status().code(), 403);
    assert!(format!("{err:?}").contains("clone-deep-part"));
    assert_eq!(unit.live(), before, "nothing is copied");
}

#[test]
fn a_trashed_part_is_skipped_and_the_answer_names_it() {
    let (kind, unit) = (shared(), unit_with_source());
    // no secret anywhere: the notice is the skip alone
    unit.seed("urn:memory:p2", f(&[("title", &["Step two"])]));
    unit.seed(
        SRC,
        f(&[
            ("title", &["Soup"]),
            ("steps", &["urn:memory:p1", "urn:memory:p2"]),
        ]),
    );
    run(&kind, &unit, &ask("note.delete").on("urn:memory:p2")).expect("a delete of a part");
    let made = clone_of(&kind, &unit).expect("a clone");
    assert_eq!(made.text, "clone-done-skipped-trashed");
    assert_eq!(
        stored(&unit, &made.record).unwrap().fields["steps"].len(),
        1
    );
}

#[test]
fn both_notices_are_named_together_and_a_plain_clone_says_only_done() {
    let (kind, unit) = (shared(), unit_with_source());
    run(&kind, &unit, &ask("note.delete").on("urn:memory:p1")).expect("a delete of a part");
    let made = clone_of(&kind, &unit).expect("a clone");
    assert_eq!(made.text, "clone-done-secret-empty-skipped-trashed");
    let unit = MemoryUnit::new();
    unit.seed(SRC, f(&[("title", &["Soup"])]));
    assert_eq!(clone_of(&kind, &unit).unwrap().text, "note-clone-done");
}

#[test]
fn a_part_of_another_kind_refuses_the_clone_with_clone_foreign_part() {
    use fs_kernel_types::{BasicType, FieldDescription};
    let description = shared().description().clone().field(
        FieldDescription::new("files", BasicType::Reference)
            .multiple()
            .target("File"),
    );
    let mut kind = ResolvedKind::new(description).owning("files");
    kind = kind.joining("clone");
    let unit = MemoryUnit::new();
    unit.seed("urn:memory:f1", f(&[("title", &["a.txt"])]));
    unit.seed(
        SRC,
        f(&[("title", &["Soup"]), ("files", &["urn:memory:f1"])]),
    );
    let before = unit.live();
    let err = clone_of(&kind, &unit).expect_err("refused");
    assert_eq!(err.status().code(), 403);
    assert!(format!("{err:?}").contains("clone-foreign-part"));
    assert_eq!(unit.live(), before);
}
