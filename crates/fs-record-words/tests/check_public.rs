//! The public field checks as a host that composes records calls them (an owned part), and as the words call them.
//!
//! Pattern: Test double (none needed) - plain values and the sheet-only kinds of the kit support.

mod support;

use fs_kernel_types::{BasicType, FieldDescription, TypeDescription};
use fs_record_words::{Fields, ReadOnly, ResolvedKind, checked_fields, require_complete};
use support::{extending, extending_with_describes, note};

fn fields(rows: &[(&str, &[&str])]) -> Fields {
    rows.iter()
        .map(|(k, v)| ((*k).to_owned(), v.iter().map(|t| (*t).to_owned()).collect()))
        .collect()
}

#[test]
fn a_part_of_known_fields_with_good_values_is_checked_to_canonical_texts() {
    let checked = checked_fields(
        &note(),
        &fields(&[("title", &["x"]), ("servings", &["4"])]),
        ReadOnly::OnceStored,
    )
    .expect("fine");
    assert_eq!(checked, fields(&[("title", &["x"]), ("servings", &["4"])]));
}

#[test]
fn an_unknown_field_two_values_and_a_bad_value_are_refused() {
    let kind = note();
    for asked in [
        fields(&[("nope", &["x"])]),
        fields(&[("title", &["a", "b"])]),
        fields(&[("servings", &["many"])]),
    ] {
        assert!(checked_fields(&kind, &asked, ReadOnly::Refused).is_err());
    }
}

#[test]
fn a_read_only_field_is_refused_as_the_caller_says() {
    let kind = extending_with_describes();
    let asked = fields(&[("describes", &["https://example.net/r/1"])]);
    assert!(checked_fields(&kind, &asked, ReadOnly::Refused).is_err());
    assert!(checked_fields(&kind, &asked, ReadOnly::OnceStored).is_ok());
}

#[test]
fn the_id_the_store_makes_is_refused_under_once_stored_and_under_refused() {
    let kind = extending();
    let asked = fields(&[("id", &["https://example.net/r/1"])]);
    assert!(checked_fields(&kind, &asked, ReadOnly::Refused).is_err());
    assert!(checked_fields(&kind, &asked, ReadOnly::OnceStored).is_err());
}

#[test]
fn a_missing_required_field_is_refused_but_the_made_id_is_not_missing() {
    assert!(require_complete(&note(), &fields(&[("servings", &["4"])])).is_err());
    assert!(require_complete(&note(), &fields(&[("title", &["x"])])).is_ok());
    assert!(require_complete(&extending(), &fields(&[("name", &["x"])])).is_ok());
    assert!(require_complete(&extending(), &fields(&[("name", &[""])])).is_err());
}

#[test]
fn the_id_is_refused_by_name_even_when_the_kind_does_not_mark_it_read_only() {
    let description = TypeDescription::new("Loose", "looses", "as2:Note", "Note")
        .field(FieldDescription::new("id", BasicType::Reference));
    let kind = ResolvedKind::new(description);
    let asked = fields(&[("id", &["https://example.net/r/1"])]);
    assert!(checked_fields(&kind, &asked, ReadOnly::Refused).is_err());
    assert!(checked_fields(&kind, &asked, ReadOnly::OnceStored).is_err());
}
