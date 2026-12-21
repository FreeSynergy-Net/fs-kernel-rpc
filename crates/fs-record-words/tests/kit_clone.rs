//! The kit rows of the word `clone`, one per floor of CUT-object-layer section 15.
//! Pattern: Conformance kit - every row runs the word as an implementor of the host would, on the in-memory unit.
#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

mod support;
mod words_support;

use support::*;
use words_support::*;

use fs_kernel_interfaces::module::Actor;
use fs_record_words::{Derived, MemoryUnit, ResolvedKind};

fn unit_with_source() -> MemoryUnit {
    let unit = MemoryUnit::new();
    unit.seed("urn:memory:p1", f(&[("title", &["Step one"])]));
    unit.seed(
        "urn:memory:p2",
        f(&[("title", &["Step two"]), ("locked", &["pin"])]),
    );
    unit.seed(
        SRC,
        f(&[
            ("title", &["Soup"]),
            ("servings", &["4"]),
            ("locked", &["hunter2"]),
            ("audience", &["everyone"]),
            ("steps", &["urn:memory:p1", "urn:memory:p2"]),
            ("related", &["urn:memory:other"]),
        ]),
    );
    unit
}

fn clone_of(
    kind: &ResolvedKind,
    unit: &MemoryUnit,
) -> Result<fs_kernel_interfaces::module::Applied, fs_kernel_interfaces::module::Refusal> {
    run(kind, unit, &ask("note.clone").on(SRC))
}

#[test]
fn a_clone_is_a_new_record_with_the_values_and_the_source_untouched() {
    let (kind, unit) = (shared(), unit_with_source());
    let made = clone_of(&kind, &unit).expect("a clone");
    let copy = stored(&unit, &made.record).expect("the copy");
    assert_ne!(copy.id, SRC);
    assert_eq!(copy.fields["title"], ["Soup"]);
    assert_eq!(copy.fields["servings"], ["4"]);
    assert_eq!(
        stored(&unit, SRC).unwrap().revision,
        "0",
        "the source is not written"
    );
}

#[test]
fn a_clone_never_copies_rights_or_audience() {
    let (kind, unit) = (shared(), unit_with_source());
    let made = clone_of(&kind, &unit).expect("a clone");
    assert!(
        !stored(&unit, &made.record)
            .unwrap()
            .fields
            .contains_key("audience")
    );
}

#[test]
fn an_unreadable_field_refuses_the_whole_clone() {
    let (kind, unit) = (shared(), unit_with_source());
    unit.hide_a_field_of(SRC);
    let before = unit.live();
    assert_eq!(
        clone_of(&kind, &unit).expect_err("refused").status().code(),
        403
    );
    assert_eq!(unit.live(), before, "nothing is copied without the field");
}

#[test]
fn an_unreadable_field_of_an_owned_part_refuses_the_whole_clone() {
    let (kind, unit) = (shared(), unit_with_source());
    unit.hide_a_field_of("urn:memory:p2");
    let before = unit.live();
    assert_eq!(
        clone_of(&kind, &unit).expect_err("refused").status().code(),
        403
    );
    assert_eq!(unit.live(), before);
}

#[test]
fn a_secret_is_left_empty_with_a_notice() {
    let (kind, unit) = (shared(), unit_with_source());
    let made = clone_of(&kind, &unit).expect("a clone");
    assert_eq!(made.text, "clone-done-secret-empty");
    assert!(
        !stored(&unit, &made.record)
            .unwrap()
            .fields
            .contains_key("locked")
    );
    let part = stored(&unit, &made.record).unwrap().fields["steps"][1].clone();
    assert!(
        !stored(&unit, &part).unwrap().fields.contains_key("locked"),
        "also in an owned part"
    );
}

#[test]
fn a_clone_is_exactly_one_new_record_with_the_values_of_the_source() {
    // `WriteKind::Copy` is always ONE own-layer record (it has no layer argument): there is nothing else a word could ask for
    let (kind, unit) = (shared(), MemoryUnit::new());
    unit.seed(SRC, f(&[("title", &["Shipped"])]));
    let made = clone_of(&kind, &unit).expect("a clone");
    let copy = stored(&unit, &made.record).unwrap();
    assert_eq!(copy.fields["title"], ["Shipped"]);
    assert_eq!(unit.live(), 2);
}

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
fn a_clone_asks_the_rules_of_create_first() {
    let kind = shared().ruling(
        "create",
        spec("sender.is-person", &[], vec![]),
        "note.rule.persons",
    );
    let unit = unit_with_source();
    let bot = run(&kind, &unit, &ask("note.clone").on(SRC).by(Actor::Bot));
    assert_eq!(bot.expect_err("create's rule holds").status().code(), 403);
    run(&kind, &unit, &ask("note.clone").on(SRC)).expect("a person may create, so clone");
}

#[test]
fn the_anchor_flag_is_never_copied_and_the_anchor_is_never_cloned() {
    let (kind, unit) = (shared(), unit_with_source());
    let made = clone_of(&kind, &unit).expect("a clone");
    assert!(!stored(&unit, &made.record).unwrap().anchor);
    unit.anchored(SRC);
    let before = unit.live();
    assert_eq!(
        clone_of(&kind, &unit)
            .expect_err("the anchor")
            .status()
            .code(),
        403
    );
    assert_eq!(unit.live(), before);
}

#[test]
fn the_source_is_shown_only_to_who_can_see_it() {
    let (kind, unit) = (shared(), unit_with_source());
    let made = clone_of(&kind, &unit).expect("a clone");
    assert!(
        matches!(stored(&unit, &made.record).unwrap().derived, Derived::From(s) if s.as_str() == SRC)
    );
    unit.hide(SRC);
    assert_eq!(
        stored(&unit, &made.record).unwrap().derived,
        Derived::Withheld,
        "no id of the hidden source"
    );
}

#[test]
fn a_clone_is_one_undo_unit_that_takes_the_record_and_its_parts_away() {
    let (kind, unit) = (shared(), unit_with_source());
    let before = unit.live();
    let made = clone_of(&kind, &unit).expect("a clone");
    assert_eq!(unit.live(), before + 3, "the record and two parts");
    assert!(unit.undo_last(made.change.as_ref().expect("a change")));
    assert_eq!(unit.live(), before);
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
fn a_kind_with_its_own_door_never_has_the_word() {
    let reserved = shared().reserved_for_its_door();
    assert!(!reserved.joins("clone") && !reserved.joins("link") && !reserved.joins("archive"));
    assert!(
        reserved.joins("update"),
        "only the shared second-wave words are struck"
    );
    assert!(
        reserved
            .words()
            .all(|w| !["clone", "link", "unlink", "archive", "unarchive"].contains(&w))
    );
    let unit = unit_with_source();
    assert_eq!(
        clone_of(&reserved, &unit)
            .expect_err("absent")
            .status()
            .code(),
        404
    );
}

#[test]
fn a_kind_that_did_not_join_has_no_word_and_a_clone_takes_no_values() {
    let unit = unit_with_source();
    assert_eq!(
        clone_of(&note(), &unit)
            .expect_err("absent")
            .status()
            .code(),
        404
    );
    let err = run(
        &shared(),
        &unit,
        &ask("note.clone").on(SRC).arg("title", "Other"),
    )
    .expect_err("no values");
    assert_eq!(err.status().code(), 400);
}

#[test]
fn a_record_in_the_trash_is_not_cloned() {
    let (kind, unit) = (shared(), unit_with_source());
    run(&kind, &unit, &ask("note.delete").on(SRC)).expect("a delete");
    assert_eq!(
        clone_of(&kind, &unit).expect_err("trashed").status().code(),
        404
    );
}

#[test]
fn a_required_field_the_program_sets_blocks_the_clone() {
    let mut kind = extending_with_describes();
    kind = kind.joining("clone");
    let unit = MemoryUnit::new();
    unit.seed(
        SRC,
        f(&[
            ("name", &["Ada"]),
            ("describes", &["https://example.net/people/ada"]),
        ]),
    );
    assert_eq!(
        clone_of(&kind, &unit)
            .expect_err("describes is not copied")
            .status()
            .code(),
        400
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
fn the_words_are_absent_by_nature_even_when_the_sheet_forgets_to_strike_them() {
    use fs_record_words::Nature;
    let unit = unit_with_source();
    for nature in [
        Nature::Anchor,
        Nature::Account,
        Nature::Vault,
        Nature::SecretRecord,
    ] {
        // joined AFTER the nature, and the sheet never calls `reserved_for_its_door`
        let kind = shared().being(nature);
        for word in ["clone", "link", "unlink", "archive", "unarchive"] {
            assert!(!kind.joins(word), "{word} present on {nature:?}");
            assert!(
                !kind.clone().joining(word).joins(word),
                "joining brings it back on {nature:?}"
            );
        }
        assert!(
            kind.words()
                .all(|w| !["clone", "link", "unlink", "archive", "unarchive"].contains(&w))
        );
        assert!(kind.joins("update"), "only the five are struck");
        assert_eq!(
            clone_of(&kind, &unit).expect_err("absent").status().code(),
            404
        );
        for word in ["link", "archive"] {
            assert_eq!(
                run(
                    &kind,
                    &unit,
                    &ask(&format!("note.{word}"))
                        .on(SRC)
                        .arg("related", "urn:memory:x")
                )
                .expect_err("absent")
                .status()
                .code(),
                404
            );
        }
        // a sheet may add the explicit strike on top; it never removes the derived one
        assert!(!kind.reserved_for_its_door().joins("clone"));
    }
}

#[test]
fn a_field_of_basic_type_secret_is_derived_and_cloned_empty_with_the_notice() {
    use fs_types::{BasicType, FieldDescription};
    // no `keeping_secret` anywhere: the type says it, the host cannot forget it
    let description = shared().description().clone();
    let mut plain =
        ResolvedKind::new(description.field(FieldDescription::new("token", BasicType::Secret)))
            .owning("steps");
    for word in ["create", "clone"] {
        plain = plain.joining(word);
    }
    assert!(
        plain.joins("clone"),
        "ordinary secret fields keep the five words"
    );
    let unit = MemoryUnit::new();
    unit.seed(
        SRC,
        f(&[
            ("title", &["Soup"]),
            ("token", &["abc"]),
            ("locked", &["x"]),
        ]),
    );
    let made = clone_of(&plain, &unit).expect("a clone");
    assert_eq!(made.text, "clone-done-secret-empty");
    let copy = stored(&unit, &made.record).unwrap();
    assert!(!copy.fields.contains_key("token"));
    assert_eq!(copy.fields["title"], vec!["Soup".to_string()]);
}

#[test]
fn a_part_of_another_kind_refuses_the_clone_with_clone_foreign_part() {
    use fs_types::{BasicType, FieldDescription};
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

#[test]
fn the_providing_module_identity_strikes_the_words_with_no_sheet_line() {
    use fs_record_words::Provider;
    let five = ["clone", "link", "unlink", "archive", "unarchive"];
    for provider in [Provider::AnchorHolder, Provider::Accounts, Provider::Vault] {
        let kind = shared().provided_by(provider);
        assert!(five.iter().all(|w| !kind.joins(w)), "{provider:?}");
        assert!(five.iter().all(|w| !kind.clone().joining(w).joins(w)));
        assert!(kind.joins("update"));
    }
    let plain = shared().provided_by(Provider::Records);
    assert!(
        five.iter().all(|w| plain.joins(w)),
        "an ordinary module keeps them"
    );
}
