//! T12 of the cut `module-kit`.
//!
//! Pattern: Scenario test.

use fs_kernel_interfaces::object::Refused;

use super::{FormKey, FormTable};
use crate::refusal::UNKNOWN_FORM;

#[derive(Debug, PartialEq)]
enum Drawn {
    Rows,
    Tiles,
}

fn key(form: &str) -> FormKey {
    FormKey::parse(form).expect("a form")
}

fn table() -> FormTable<Drawn> {
    let mut table = FormTable::new();
    table
        .register(key("rows@1.0.0"), Drawn::Rows)
        .and_then(|t| t.register(key("tiles@1.1"), Drawn::Tiles))
        .expect("two forms");
    table
}

#[test]
fn t12_the_patch_does_not_count_and_another_minor_is_not_served() {
    let table = table();
    for form in ["rows@1.0", "rows@1.0.0", "rows@1.0.3"] {
        assert_eq!(table.get(form), Some(&Drawn::Rows), "{form}");
    }
    assert_eq!(table.get("tiles@1.1.9"), Some(&Drawn::Tiles));
    for form in [
        "rows@1.1",
        "rows@2.0",
        "row@1.0",
        "rows",
        "rows@1",
        "@1.0",
        "rows@1.0-rc",
        "",
    ] {
        assert_eq!(table.get(form), None, "{form}");
    }
}

#[test]
fn an_unknown_form_names_the_forms_there_are() {
    let problem = table().served("rows@1.1").expect_err("not served");
    assert_eq!(problem.problem_type, UNKNOWN_FORM);
    assert_eq!(problem.status, 404);
    assert_eq!(problem.detail, "this module draws rows@1.0, tiles@1.1");
}

#[test]
fn a_form_is_drawn_by_one_entry_only() {
    let mut table = table();
    let again = table.register(key("rows@1.0.7"), Drawn::Tiles).map(|_| ());
    assert_eq!(again, Err(Refused::Taken("rows@1.0".to_owned())));
    assert_eq!(table.get("rows@1.0"), Some(&Drawn::Rows));
}
