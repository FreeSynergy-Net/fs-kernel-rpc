//! The kit rows of the anchor reference: the fact `about.stored.ref.<field>.anchor` and the leaf `record.is-anchor(field=..)`.
//! Pattern: Conformance kit - every row runs the words as an implementor of the host would, on the in-memory unit.
#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

mod support;

use support::*;

use fs_record_words::{Fields, MemoryUnit};

// ---- anchor reference (`record.is-anchor(field=..)`) ----------------------------------------------------------------------

fn stored_with(unit: &MemoryUnit, title: &str, steps: Option<&str>) -> String {
    let mut fields = Fields::new();
    fields.insert("title".into(), vec![title.into()]);
    if let Some(steps) = steps {
        fields.insert("steps".into(), vec![steps.into()]);
    }
    let id = format!("urn:memory:s-{title}");
    unit.seed(&id, fields);
    id
}

fn guard(field: &str) -> fs_kernel_interfaces::object::ConditionSpec {
    spec(
        "not",
        &[],
        vec![spec("record.is-anchor", &[("field", field)], vec![])],
    )
}

#[test]
fn anchor_ref_yes_for_the_describer_no_for_another_open_for_the_rest() {
    let kind = note().ruling("delete", guard("steps"), "note.rule.describes-me");
    let unit = MemoryUnit::new();
    let me = stored_with(&unit, "Me", None);
    unit.anchored(&me);
    let about_me = stored_with(&unit, "AboutMe", Some(&me));
    let about_other = stored_with(&unit, "AboutOther", Some("urn:memory:elsewhere"));
    let absent = stored_with(&unit, "Absent", None);
    let no =
        run(&kind, &unit, &ask("note.delete").on(&about_me)).expect_err("describes the anchor");
    assert_eq!(
        (no.status().code(), no.detail()),
        (403, "note.rule.describes-me")
    );
    run(&kind, &unit, &ask("note.delete").on(&about_other)).expect("points elsewhere: allowed");
    // absent value: no fact, the leaf is open, the rule refuses (fail closed)
    assert_eq!(
        run(&kind, &unit, &ask("note.delete").on(&absent))
            .expect_err("open")
            .status()
            .code(),
        403
    );
    // a non-reference field (`title`): no fact, open, refused
    let kind = note().ruling("delete", guard("title"), "note.rule.describes-me");
    assert_eq!(
        run(&kind, &unit, &ask("note.delete").on(&absent))
            .expect_err("open")
            .status()
            .code(),
        403
    );
}

#[test]
fn anchor_ref_without_a_known_anchor_is_open_never_no() {
    let kind = note().ruling("delete", guard("steps"), "note.rule.describes-me");
    let unit = MemoryUnit::new();
    let some = stored_with(&unit, "Some", Some("urn:memory:elsewhere"));
    assert_eq!(
        run(&kind, &unit, &ask("note.delete").on(&some))
            .expect_err("open")
            .status()
            .code(),
        403,
        "no anchor known: no fact, so the rule cannot pass"
    );
}

#[test]
fn anchor_ref_unit_text_that_is_no_reference_gives_no_fact() {
    let kind = note().ruling("delete", guard("steps"), "note.rule.describes-me");
    let unit = MemoryUnit::new();
    let me = stored_with(&unit, "Me", None);
    let about_other = stored_with(&unit, "AboutOther", Some("urn:memory:elsewhere"));
    unit.anchored("not a reference");
    assert_eq!(
        run(&kind, &unit, &ask("note.delete").on(&about_other))
            .expect_err("unparsable anchor: open, refused")
            .status()
            .code(),
        403,
        "a unit whose anchor text does not parse says nothing (fail closed)"
    );
    unit.anchored(&me);
    run(&kind, &unit, &ask("note.delete").on(&about_other)).expect("known anchor: allowed");
}

#[test]
fn anchor_ref_unparsable_field_value_gives_no_fact() {
    let kind = note().ruling("delete", guard("steps"), "note.rule.describes-me");
    let unit = MemoryUnit::new();
    let me = stored_with(&unit, "Me", None);
    unit.anchored(&me);
    let broken = stored_with(&unit, "Broken", Some("not a reference"));
    assert_eq!(
        run(&kind, &unit, &ask("note.delete").on(&broken))
            .expect_err("unparsable value: open, refused")
            .status()
            .code(),
        403
    );
}

#[test]
fn anchor_ref_canonical_variant_compares_equal() {
    let kind = note().ruling("delete", guard("steps"), "note.rule.describes-me");
    let unit = MemoryUnit::new();
    let me = stored_with(&unit, "Me", None);
    // the reference parser trims: blanks around the unit's text or the field value are the same id
    unit.anchored(&format!("  {me}  "));
    let about_me = stored_with(&unit, "AboutMe", Some(&format!(" {me}")));
    let no =
        run(&kind, &unit, &ask("note.delete").on(&about_me)).expect_err("describes the anchor");
    assert_eq!(no.detail(), "note.rule.describes-me");
}

#[test]
fn anchor_ref_typed_builder_sets_the_typed_value() {
    use fs_kernel_types::{BasicValue, Reference};
    use fs_record_words::Stored;
    let anchor = Reference::parse("urn:memory:me").expect("a reference");
    let stored = Stored::new("urn:memory:x", "1", Fields::new()).with_anchor(anchor.clone());
    assert_eq!(stored.anchor_id, Some(anchor));
    assert_eq!(
        Stored::new("urn:memory:x", "1", Fields::new()).anchor_id,
        None
    );
}
