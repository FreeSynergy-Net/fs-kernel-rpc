//! `unknown_makers` and `words`: what a host needs to refuse a start early.
//!
//! Pattern: Test double (none needed) - plain values.

use fs_kernel_interfaces::object::ConditionSpec;
use fs_record_words::ResolvedKind;
use fs_types::TypeDescription;

fn spec(kind: &str) -> ConditionSpec {
    let mut spec = ConditionSpec::default();
    spec.kind = kind.into();
    spec
}

#[test]
fn a_rule_with_an_unknown_maker_is_found() {
    let kind = ResolvedKind::new(TypeDescription::new("Note", "notes", "as2:Note", "Note"))
        .joining("create")
        .ruling("create", spec("no.such.leaf"), "text.refused");
    assert_eq!(kind.unknown_makers(), vec!["no.such.leaf".to_owned()]);
    assert_eq!(kind.words().collect::<Vec<_>>(), vec!["create"]);
}

#[test]
fn a_kind_without_rules_has_none() {
    let kind = ResolvedKind::new(TypeDescription::new("Note", "notes", "as2:Note", "Note"));
    assert_eq!(kind.unknown_makers(), Vec::<String>::new());
}

#[test]
fn a_naming_field_the_description_lacks_is_refused_at_build() {
    use fs_record_words::FieldName;
    let description = TypeDescription::new("Note", "notes", "as2:Note", "Note").field(
        fs_types::FieldDescription::new("title", fs_types::BasicType::Text),
    );
    let good = ResolvedKind::new(description.clone())
        .naming(FieldName::parse("title").unwrap())
        .expect("the field exists");
    assert_eq!(good.names().unwrap().as_str(), "title");
    let missing = FieldName::parse("nope").unwrap();
    let refused = ResolvedKind::new(description).naming(missing.clone());
    assert_eq!(refused.err(), Some(missing));
    assert!(FieldName::parse("a b").is_none() && FieldName::parse("").is_none());
}
