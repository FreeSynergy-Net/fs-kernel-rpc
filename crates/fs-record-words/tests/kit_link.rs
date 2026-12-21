//! The kit rows of the words `link` and `unlink`, one per floor of CUT-object-layer section 15.
//! Pattern: Conformance kit - every row runs the words as an implementor of the host would, on the in-memory unit.
#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

mod support;
mod words_support;

use support::*;
use words_support::*;

use fs_record_words::{MemoryUnit, ResolvedKind};

const TARGET: &str = "urn:memory:t1";

fn world() -> MemoryUnit {
    let unit = MemoryUnit::new();
    unit.seed(TARGET, f(&[("title", &["Bread"])]));
    unit.seed(SRC, f(&[("title", &["Collection"])]));
    unit
}

fn link(
    kind: &ResolvedKind,
    unit: &MemoryUnit,
    field: &str,
    to: &str,
) -> Result<fs_kernel_interfaces::module::Applied, fs_kernel_interfaces::module::Refusal> {
    run(kind, unit, &ask("note.link").on(SRC).arg(field, to))
}

fn code(
    r: Result<fs_kernel_interfaces::module::Applied, fs_kernel_interfaces::module::Refusal>,
) -> u16 {
    r.expect_err("a refusal").status().code()
}

#[test]
fn a_link_and_an_unlink_ask_the_rules_of_update_first() {
    use fs_kernel_interfaces::module::Actor;
    let kind = shared().ruling(
        "update",
        spec("sender.is-person", &[], vec![]),
        "note.rule.persons",
    );
    let unit = world();
    let bot = run(
        &kind,
        &unit,
        &ask("note.link")
            .on(SRC)
            .arg("related", "urn:memory:t1")
            .by(Actor::Bot),
    );
    assert_eq!(code(bot), 403, "update's rule holds for link");
    assert!(!stored(&unit, SRC).unwrap().fields.contains_key("related"));
    link(&kind, &unit, "related", "urn:memory:t1").expect("a person may update, so link");
    let bot = run(
        &kind,
        &unit,
        &ask("note.unlink")
            .on(SRC)
            .arg("related", "urn:memory:t1")
            .by(Actor::Bot),
    );
    assert_eq!(code(bot), 403, "update's rule holds for unlink");
}

#[test]
fn a_link_puts_the_existing_object_in_the_holder_and_writes_nothing_else() {
    let (kind, unit) = (shared(), world());
    let before = unit.live();
    link(&kind, &unit, "related", TARGET).expect("a link");
    assert_eq!(stored(&unit, SRC).unwrap().fields["related"], [TARGET]);
    assert_eq!(unit.live(), before, "no copy, no new id");
    let target = stored(&unit, TARGET).unwrap();
    assert_eq!(
        target.revision, "0",
        "a link grants the target nothing and writes nothing to it"
    );
    assert!(!target.fields.contains_key("related"));
}

#[test]
fn a_hidden_target_a_deleted_one_and_one_never_there_are_the_same_answer() {
    let (kind, unit) = (shared(), world());
    unit.seed("urn:memory:t2", f(&[("title", &["Gone"])]));
    unit.seed("urn:memory:t3", f(&[("title", &["Hidden"])]));
    unit.hide("urn:memory:t3");
    run(&kind, &unit, &ask("note.delete").on("urn:memory:t2")).expect("a delete");
    let never = link(&kind, &unit, "related", "urn:memory:nope").expect_err("never there");
    let hidden = link(&kind, &unit, "related", "urn:memory:t3").expect_err("hidden");
    let deleted = link(&kind, &unit, "related", "urn:memory:t2").expect_err("deleted");
    assert_eq!(never.status().code(), 404);
    assert_eq!(format!("{never:?}"), format!("{hidden:?}"));
    assert_eq!(format!("{never:?}"), format!("{deleted:?}"));
}

#[test]
fn only_a_field_the_sheet_lists_takes_links_and_never_an_owned_one() {
    let (kind, unit) = (shared(), world());
    assert_eq!(
        code(link(&kind, &unit, "steps", TARGET)),
        400,
        "an owned field: a link must not become ownership"
    );
    assert_eq!(
        code(link(&kind, &unit, "title", TARGET)),
        400,
        "not a reference field"
    );
    assert_eq!(code(link(&kind, &unit, "nothing", TARGET)), 400);
    let plain = note().joining("link");
    assert_eq!(
        code(link(&plain, &unit, "steps", TARGET)),
        400,
        "not listed as linking"
    );
}

#[test]
fn the_holder_sheet_says_which_kind_it_accepts() {
    let (kind, unit) = (shared(), world());
    unit.declare_kind(TARGET, "Photo");
    assert_eq!(code(link(&kind, &unit, "related", TARGET)), 400);
    assert!(!stored(&unit, SRC).unwrap().fields.contains_key("related"));
}

#[test]
fn a_link_is_checked_before_it_is_written() {
    let (kind, unit) = (shared(), world());
    assert_eq!(code(link(&kind, &unit, "related", "not a reference")), 400);
    assert_eq!(
        code(link(&kind, &unit, "related", SRC)),
        400,
        "not to itself"
    );
    link(&kind, &unit, "related", TARGET).expect("a link");
    assert_eq!(
        code(link(&kind, &unit, "related", TARGET)),
        400,
        "already linked"
    );
    let two = run(
        &kind,
        &unit,
        &ask("note.link")
            .on(SRC)
            .arg("related", TARGET)
            .arg("related", TARGET),
    );
    assert_eq!(code(two), 400, "one object per command");
}

#[test]
fn a_kind_that_did_not_join_or_has_its_own_door_has_no_link() {
    let unit = world();
    assert_eq!(code(link(&note(), &unit, "steps", TARGET)), 404);
    assert_eq!(
        code(link(
            &shared().reserved_for_its_door(),
            &unit,
            "related",
            TARGET
        )),
        404
    );
}

#[test]
fn an_unlink_takes_the_link_out_and_never_touches_the_target() {
    let (kind, unit) = (shared(), world());
    let linked = link(&kind, &unit, "related", TARGET).expect("a link");
    run(
        &kind,
        &unit,
        &ask("note.unlink").on(SRC).arg("related", TARGET),
    )
    .expect("an unlink");
    assert_eq!(
        stored(&unit, SRC).unwrap().fields["related"],
        Vec::<String>::new()
    );
    assert_eq!(stored(&unit, TARGET).unwrap().revision, "0");
    assert!(linked.change.is_some());
    assert_eq!(
        code(run(
            &kind,
            &unit,
            &ask("note.unlink").on(SRC).arg("related", TARGET)
        )),
        400,
        "not linked any more"
    );
}

#[test]
fn a_link_to_a_deleted_or_hidden_target_is_still_offered_for_unlink() {
    let (kind, unit) = (shared(), world());
    link(&kind, &unit, "related", TARGET).expect("a link");
    unit.hide(TARGET);
    run(
        &kind,
        &unit,
        &ask("note.unlink").on(SRC).arg("related", TARGET),
    )
    .expect("an unlink of a hidden one");
    assert_eq!(
        stored(&unit, SRC).unwrap().fields["related"],
        Vec::<String>::new()
    );
}

#[test]
fn a_link_and_an_unlink_are_one_undo_unit_each() {
    let (kind, unit) = (shared(), world());
    let made = link(&kind, &unit, "related", TARGET).expect("a link");
    assert!(unit.undo_last(made.change.as_ref().unwrap()));
    assert!(!stored(&unit, SRC).unwrap().fields.contains_key("related"));
}

#[test]
fn the_anchor_record_takes_no_link_whatever_the_sheet_says() {
    let (kind, unit) = (shared(), world());
    unit.anchored(SRC);
    assert_eq!(code(link(&kind, &unit, "related", "urn:memory:other")), 403);
}
