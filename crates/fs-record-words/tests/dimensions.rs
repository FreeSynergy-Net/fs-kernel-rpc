//! Kit rows: a `measure` field with a dimension is checked against the dimension registry of the kind.
//! Pattern: Conformance kit - every row runs the words as a host would, on the in-memory unit.
#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

mod support;

use std::sync::Arc;

use support::*;

use fs_kernel_types::{
    BasicRules, BasicType, CheckedName as _, DimensionName, Dimensions, FieldDescription,
    TypeDescription, UcumTable,
};
use fs_record_words::{MemoryUnit, ResolvedKind};

fn dish_with(dimension: &str) -> ResolvedKind {
    let description = TypeDescription::new("Dish", "dishes", "as2:Note", "Dish")
        .field(FieldDescription::new("title", BasicType::Text).required())
        .field(
            FieldDescription::new("yield", BasicType::Measure)
                .dimension(DimensionName::parse(dimension).unwrap()),
        );
    ResolvedKind::new(description).joining("create")
}

fn makes(kind: &ResolvedKind, text: &str) -> Result<(), u16> {
    let unit = MemoryUnit::new();
    run(
        kind,
        &unit,
        &ask("dish.create").arg("title", "Soup").arg("yield", text),
    )
    .map(|_| ())
    .map_err(|refusal| refusal.status().code())
}

#[test]
fn a_counted_measure_of_the_number_dimension_is_accepted() {
    assert_eq!(makes(&dish_with("number"), "4 ucum:{serving}"), Ok(()));
}

#[test]
fn a_unit_of_another_dimension_is_refused() {
    assert_eq!(makes(&dish_with("number"), "4 ucum:g"), Err(400));
}

#[test]
fn a_dimension_the_registry_lacks_is_refused() {
    assert_eq!(
        makes(&dish_with("no-such-dimension"), "4 ucum:{serving}"),
        Err(400)
    );
}

#[test]
fn plain_text_is_refused() {
    assert_eq!(makes(&dish_with("number"), "four servings"), Err(400));
}

#[test]
fn a_host_registry_replaces_the_standard_one() {
    // the host's `mass` knows the gram only
    let own = r#"
[[dimension]]
name = "mass"
scale = "linear"
rounding = "half-even"
units = ["g"]
"#;
    let rules = BasicRules::standard()
        .with_dimensions(Dimensions::from_toml(own, &UcumTable).expect("a registry"));
    let kind = dish_with("mass").with_basic(Arc::new(rules));
    assert_eq!(makes(&kind, "250 ucum:g"), Ok(()));
    assert_eq!(makes(&kind, "2 ucum:kg"), Err(400));
    // the standard registry accepts the kilogram
    assert_eq!(makes(&dish_with("mass"), "2 ucum:kg"), Ok(()));
}

#[test]
fn the_loud_builder_builds_with_the_standard_registry() {
    let description = TypeDescription::new("Dish", "dishes", "as2:Note", "Dish");
    assert!(ResolvedKind::try_new(description).is_ok());
}

fn field_of(problem: &fs_record_words::KindProblem) -> String {
    problem.to_string()
}

#[test]
fn a_kind_with_a_known_dimension_resolves_loud() {
    let description = dish_with("number").description().clone();
    assert!(ResolvedKind::try_new(description).is_ok());
}

#[test]
fn a_kind_with_an_unknown_dimension_is_refused_at_start_naming_both() {
    let description = dish_with("nosuchdim").description().clone();
    let problem = ResolvedKind::try_new(description).err().expect("refused");
    let said = field_of(&problem);
    assert!(
        said.contains("yield") && said.contains("nosuchdim"),
        "{said}"
    );
}

#[test]
fn a_measure_field_without_a_dimension_is_unchanged() {
    let description = TypeDescription::new("Dish", "dishes", "as2:Note", "Dish")
        .field(FieldDescription::new("yield", BasicType::Measure));
    assert!(ResolvedKind::try_new(description).is_ok());
}

#[test]
fn a_host_registry_without_mass_refuses_a_mass_field_at_start() {
    let own = r#"
[[dimension]]
name = "length"
scale = "linear"
rounding = "half-even"
units = ["m"]
"#;
    let rules = BasicRules::standard()
        .with_dimensions(Dimensions::from_toml(own, &UcumTable).expect("a registry"));
    let problem = dish_with("mass")
        .try_with_basic(Arc::new(rules))
        .err()
        .expect("refused");
    let said = field_of(&problem);
    assert!(said.contains("yield") && said.contains("mass"), "{said}");
}
