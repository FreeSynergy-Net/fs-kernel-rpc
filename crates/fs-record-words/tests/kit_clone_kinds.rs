//! The kit rows of the word `clone`: kinds that never have it, and what blocks a clone.
//! Pattern: Conformance kit - every row runs the word as an implementor of the host would, on the in-memory unit.
#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

mod support;
mod words_support;

use support::*;
use words_support::*;

use fs_record_words::{MemoryUnit, ResolvedKind};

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
    use fs_kernel_types::{BasicType, FieldDescription};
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
