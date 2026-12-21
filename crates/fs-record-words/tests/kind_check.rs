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
    assert!(kind.unknown_makers().is_empty());
}
