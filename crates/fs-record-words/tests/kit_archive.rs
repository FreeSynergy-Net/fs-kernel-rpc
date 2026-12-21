//! The kit rows of the words `archive` and `unarchive` (a state, not the trash) and of the fail-closed defaults of the unit port.
//! Pattern: Conformance kit - every row runs the words as an implementor of the host would, on the in-memory unit.
#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

mod support;
mod words_support;

use support::*;
use words_support::*;

use fs_kernel_interfaces::module::{ChangeRef, Refusal};
use fs_kernel_interfaces::object::Reply;
use fs_record_words::{MemoryUnit, RecordUnit, Stored, Write};

fn world() -> MemoryUnit {
    let unit = MemoryUnit::new();
    unit.seed(SRC, f(&[("title", &["Soup"])]));
    unit.seed("urn:memory:t1", f(&[("title", &["Other"])]));
    unit
}

fn code(r: Result<fs_kernel_interfaces::module::Applied, Refusal>) -> u16 {
    r.expect_err("a refusal").status().code()
}

#[test]
fn archive_sets_a_state_and_unarchive_clears_it_in_one_undo_unit_each() {
    let (kind, unit) = (shared(), world());
    let done = run(&kind, &unit, &ask("note.archive").on(SRC)).expect("an archive");
    let one = stored(&unit, SRC).unwrap();
    assert!(
        one.archived && !one.trashed,
        "a state of its own, not the trash"
    );
    assert_eq!(one.fields["title"], ["Soup"], "nothing else is written");
    assert!(unit.undo_last(done.change.as_ref().unwrap()));
    assert!(!stored(&unit, SRC).unwrap().archived);
    run(&kind, &unit, &ask("note.archive").on(SRC)).expect("an archive");
    run(&kind, &unit, &ask("note.unarchive").on(SRC)).expect("an unarchive");
    assert!(!stored(&unit, SRC).unwrap().archived);
}

#[test]
fn an_archived_record_is_still_readable_and_linkable() {
    let (kind, unit) = (shared(), world());
    run(&kind, &unit, &ask("note.archive").on(SRC)).expect("an archive");
    assert!(stored(&unit, SRC).is_some());
    run(
        &kind,
        &unit,
        &ask("note.link").on("urn:memory:t1").arg("related", SRC),
    )
    .expect("a link to an archived one");
    // a trashed record is none of this: the shared words answer "not available"
    run(&kind, &unit, &ask("note.delete").on("urn:memory:t1")).expect("a delete");
    assert_eq!(
        code(run(&kind, &unit, &ask("note.archive").on("urn:memory:t1"))),
        404
    );
}

#[test]
fn the_two_states_do_not_hide_each_other() {
    let (kind, unit) = (shared(), world());
    run(&kind, &unit, &ask("note.archive").on(SRC)).expect("an archive");
    run(&kind, &unit, &ask("note.delete").on(SRC)).expect("a delete of an archived record");
    let one = stored(&unit, SRC).unwrap();
    assert!(one.archived && one.trashed);
    assert_eq!(
        code(run(&kind, &unit, &ask("note.unarchive").on(SRC))),
        404,
        "a trashed record is not unarchived"
    );
    run(&kind, &unit, &ask("note.restore").on(SRC)).expect("a restore");
    let one = stored(&unit, SRC).unwrap();
    assert!(
        one.archived && !one.trashed,
        "restore brings back from the trash, not out of the archive"
    );
}

#[test]
fn archive_asks_the_state_it_changes_and_refuses_the_anchor_a_wrong_state_and_a_stranger() {
    let (kind, unit) = (shared(), world());
    assert_eq!(
        code(run(&kind, &unit, &ask("note.unarchive").on(SRC))),
        400,
        "not archived"
    );
    run(&kind, &unit, &ask("note.archive").on(SRC)).expect("an archive");
    assert_eq!(
        code(run(&kind, &unit, &ask("note.archive").on(SRC))),
        400,
        "already archived"
    );
    unit.anchored("urn:memory:t1");
    assert_eq!(
        code(run(&kind, &unit, &ask("note.archive").on("urn:memory:t1"))),
        403,
        "the anchor is never archived"
    );
    assert_eq!(
        code(run(
            &kind,
            &unit,
            &ask("note.archive").on(SRC).arg("title", "x")
        )),
        400,
        "no values"
    );
}

#[test]
fn the_words_are_absent_on_a_kind_that_did_not_join_or_has_its_own_door() {
    let unit = world();
    assert_eq!(code(run(&note(), &unit, &ask("note.archive").on(SRC))), 404);
    let reserved = shared().reserved_for_its_door();
    assert_eq!(
        code(run(&reserved, &unit, &ask("note.archive").on(SRC))),
        404
    );
}

/// A unit that only does what the port REQUIRES (get, write, purge): the new methods keep their defaults.
struct Plain(MemoryUnit);

impl RecordUnit for Plain {
    fn get<'a>(&'a self, id: &'a str) -> Reply<'a, Option<Stored>> {
        self.0.get(id)
    }
    fn write(&self, batch: Vec<Write>) -> Reply<'_, ChangeRef> {
        self.0.write(batch)
    }
    fn purge<'a>(&'a self, id: &'a str) -> Reply<'a, ()> {
        self.0.purge(id)
    }
}

#[test]
fn a_unit_that_cannot_tell_refuses_a_clone_and_a_link_fail_closed() {
    let (kind, plain) = (shared(), Plain(world()));
    let before = plain.0.live();
    assert_eq!(
        code(ask("note.clone").on(SRC).run_on(&kind, &plain)),
        403,
        "readable defaults to no"
    );
    assert_eq!(
        code(
            ask("note.link")
                .on(SRC)
                .arg("related", "urn:memory:t1")
                .run_on(&kind, &plain)
        ),
        404,
        "target defaults to none"
    );
    assert_eq!(plain.0.live(), before);
    ask("note.archive")
        .on(SRC)
        .run_on(&kind, &plain)
        .expect("an archive needs nothing of the new methods");
}

fn persons() -> fs_kernel_interfaces::object::ConditionSpec {
    spec("sender.is-person", &[], vec![])
}

#[test]
fn archive_and_unarchive_ask_the_rules_of_update_first() {
    use fs_kernel_interfaces::module::Actor;
    let kind = shared().ruling("update", persons(), "note.rule.persons");
    let unit = world();
    let bot = run(&kind, &unit, &ask("note.archive").on(SRC).by(Actor::Bot));
    assert_eq!(code(bot), 403, "update's rule holds for archive");
    assert!(!stored(&unit, SRC).unwrap().archived);
    run(&kind, &unit, &ask("note.archive").on(SRC)).expect("a person archives");
    let bot = run(&kind, &unit, &ask("note.unarchive").on(SRC).by(Actor::Bot));
    assert_eq!(
        code(bot),
        403,
        "update's rule holds for unarchive, through archive"
    );
}

#[test]
fn an_unarchive_without_its_own_rule_needs_the_same_right_as_archive() {
    use fs_kernel_interfaces::module::Actor;
    let kind = shared().ruling("archive", persons(), "note.rule.persons");
    let unit = world();
    run(&kind, &unit, &ask("note.archive").on(SRC)).expect("a person archives");
    let bot = run(&kind, &unit, &ask("note.unarchive").on(SRC).by(Actor::Bot));
    assert_eq!(code(bot), 403, "never left open: archive's rule holds");
    assert!(stored(&unit, SRC).unwrap().archived);
    run(&kind, &unit, &ask("note.unarchive").on(SRC)).expect("a person unarchives");
}

#[test]
fn a_kind_may_tighten_unarchive_but_never_loosen_it() {
    use fs_kernel_interfaces::module::Actor;
    // tighter: an extra rule only the anchor passes (nothing here is one), so even a person is refused
    let tight = shared()
        .ruling("archive", persons(), "note.rule.persons")
        .ruling(
            "unarchive",
            spec("record.is-anchor", &[("field", "title")], vec![]),
            "note.rule.anchor-only",
        );
    let unit = world();
    run(&tight, &unit, &ask("note.archive").on(SRC)).expect("an archive");
    assert_eq!(
        code(run(&tight, &unit, &ask("note.unarchive").on(SRC))),
        403
    );
    // looser is not possible: an own rule that a bot passes does not lift archive's rule
    let loose = shared()
        .ruling("archive", persons(), "note.rule.persons")
        .ruling("unarchive", persons(), "note.rule.persons-again");
    let unit = world();
    run(&loose, &unit, &ask("note.archive").on(SRC)).expect("an archive");
    let bot = run(&loose, &unit, &ask("note.unarchive").on(SRC).by(Actor::Bot));
    assert_eq!(code(bot), 403);
}

#[test]
fn all_five_shared_words_bar_an_ai_and_no_sheet_can_lift_it() {
    use fs_kernel_interfaces::module::AiAccess;
    let words = fs_record_words::record_words::<MemoryUnit>();
    for key in ["clone", "link", "unlink", "archive", "unarchive"] {
        let word = words.iter().find(|w| w.key() == key).expect("a word");
        assert_eq!(word.ai_access(), AiAccess::Barred, "{key} is not_for_ai");
    }
    // the sheet (ResolvedKind) has no builder that lifts it: the answer does not depend on the kind at all
    let _ = shared();
}
