//! The kit rows of the shared write words, part 1: a sheet-only kind goes through the whole life, and what the description refuses.
//! Pattern: Conformance kit - every row runs the words as an implementor of the host would, on the in-memory unit.
#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

mod support;

use support::*;

use fs_kernel_interfaces::module::ChangeRef;
use fs_record_words::{MemoryUnit, ResolvedKind};
#[test]
fn a_sheet_only_kind_goes_through_the_whole_life() {
    let (kind, unit) = (note(), MemoryUnit::new());
    let made = created(&kind, &unit, "Soup");
    let id = made.record.clone();
    assert_eq!(stored(&unit, &id).unwrap().fields["title"], ["Soup"]);

    // an update with a stale expect is refused and changes nothing
    let stale = run(
        &kind,
        &unit,
        &ask("note.update")
            .on(&id)
            .arg("title", "Stew")
            .expecting("999"),
    );
    assert_eq!(stale.expect_err("stale").status().code(), 409);
    assert_eq!(stored(&unit, &id).unwrap().fields["title"], ["Soup"]);

    let revision = stored(&unit, &id).unwrap().revision;
    run(
        &kind,
        &unit,
        &ask("note.update")
            .on(&id)
            .arg("title", "Stew")
            .expecting(&revision),
    )
    .expect("an update");
    assert_eq!(stored(&unit, &id).unwrap().fields["title"], ["Stew"]);

    // delete goes into the trash (the kind joined restore), restore brings it back, purge only from the trash
    assert_eq!(
        run(&kind, &unit, &ask("note.purge").on(&id))
            .expect_err("not in the trash")
            .status()
            .code(),
        404
    );
    run(&kind, &unit, &ask("note.delete").on(&id)).expect("a delete");
    assert!(stored(&unit, &id).unwrap().trashed);
    run(&kind, &unit, &ask("note.restore").on(&id)).expect("a restore");
    assert!(!stored(&unit, &id).unwrap().trashed);
    run(&kind, &unit, &ask("note.delete").on(&id)).expect("a delete");
    let gone = run(&kind, &unit, &ask("note.purge").on(&id)).expect("a purge");
    assert!(stored(&unit, &id).is_none());
    assert!(!unit.keeps_image(&id), "purged for good");

    // and a change is one undo unit
    assert!(unit.undo_last(gone.change.as_ref().expect("a change")));
    assert!(
        stored(&unit, &id).is_some(),
        "the undo of the purge brings the trashed record back"
    );
}

#[test]
fn a_kind_without_restore_deletes_for_good_but_keeps_the_image() {
    let description = note().description().clone();
    let kind = ResolvedKind::new(description)
        .joining("create")
        .joining("delete");
    let unit = MemoryUnit::new();
    let id = created(&kind, &unit, "Soup").record;
    run(&kind, &unit, &ask("note.delete").on(&id)).expect("a delete");
    assert!(stored(&unit, &id).is_none());
    assert!(unit.keeps_image(&id));
}

#[test]
fn owned_parts_go_with_their_owner_in_one_unit() {
    let (kind, unit) = (note(), MemoryUnit::new());
    let step = created(&kind, &unit, "Step").record;
    let owner = run(
        &kind,
        &unit,
        &ask("note.create").arg("title", "Plan").arg("steps", &step),
    )
    .unwrap()
    .record;
    let deleted = run(&kind, &unit, &ask("note.delete").on(&owner)).expect("a delete");
    assert!(stored(&unit, &owner).unwrap().trashed && stored(&unit, &step).unwrap().trashed);
    run(&kind, &unit, &ask("note.restore").on(&owner)).expect("a restore");
    assert!(!stored(&unit, &step).unwrap().trashed);
    run(&kind, &unit, &ask("note.delete").on(&owner)).unwrap();
    run(&kind, &unit, &ask("note.purge").on(&owner)).expect("a purge");
    assert!(
        stored(&unit, &step).is_none(),
        "the part went with its owner"
    );
    let _: Option<ChangeRef> = deleted.change;
}

#[test]
fn what_the_description_refuses_is_refused() {
    let (kind, unit) = (note(), MemoryUnit::new());
    for asked in [
        ask("note.create"),                                     // a required field missing
        ask("note.create").arg("title", "a").arg("title", "b"), // two values for one
        ask("note.create").arg("title", "a").arg("nothing", "x"), // an unknown field
        ask("note.create").arg("title", "a").arg("servings", "many"), // not an integer
        ask("note.create").on("urn:memory:r1").arg("title", "a"), // a create names no record
    ] {
        assert_eq!(
            run(&kind, &unit, &asked)
                .expect_err("refused")
                .status()
                .code(),
            400
        );
    }
}

#[test]
fn a_kind_that_extends_a_base_is_created_without_the_inherited_id() {
    // the base object's `id` is required and read-only: the host sets it, so a create naming only `name` must not miss it
    let (kind, unit) = (extending(), MemoryUnit::new());
    let made = run(&kind, &unit, &ask("contact.create").arg("name", "Ada")).expect("a create");
    assert_eq!(stored(&unit, &made.record).unwrap().fields["name"], ["Ada"]);
    // an update that changes another field still passes, and the asker may not set `id`
    let revision = stored(&unit, &made.record).unwrap().revision;
    run(
        &kind,
        &unit,
        &ask("contact.update")
            .on(&made.record)
            .arg("name", "Ada L.")
            .expecting(&revision),
    )
    .expect("an update");
    let refused = run(
        &kind,
        &unit,
        &ask("contact.create").arg("name", "x").arg("id", "mine"),
    );
    assert_eq!(refused.expect_err("read-only").status().code(), 400);
    // a missing required field of the kind itself is still refused
    let missing = run(&kind, &unit, &ask("contact.create"));
    assert_eq!(missing.expect_err("name missing").status().code(), 400);
}

#[test]
fn a_required_read_only_field_the_store_does_not_make_is_still_required_on_create() {
    // `describes` is written only by natives: the generic create word must not leave it empty (only the record `id` is exempt)
    let (kind, unit) = (extending_with_describes(), MemoryUnit::new());
    let refused = run(&kind, &unit, &ask("contact.create").arg("name", "Ada"));
    assert_eq!(refused.expect_err("describes missing").status().code(), 400);
}
