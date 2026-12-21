//! The kit rows of the shared write words, part 2: the six security rows of step 0 (G4 a-f).
//! Pattern: Conformance kit - every row runs the words as an implementor of the host would, on the in-memory unit.
#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

mod support;

use support::*;

use fs_kernel_interfaces::module::{Actor, ChangeRef};
use fs_kernel_interfaces::object::Reply;
use fs_record_words::{Fields, MemoryUnit, RecordUnit, Stored, Write, WriteKind, record_words};

// ---- G4 (security rows) ---------------------------------------------------------------------------------------------------

#[test]
fn g4a_a_rule_on_stored_state_is_not_fooled_by_the_same_edit() {
    let guard = spec(
        "field.not-equal",
        &[("name", "locked"), ("of", "stored"), ("value", "yes")],
        vec![],
    );
    let kind = note().ruling("update", guard, "note.rule.locked");
    let unit = MemoryUnit::new();
    let id = run(
        &kind,
        &unit,
        &ask("note.create").arg("title", "T").arg("locked", "yes"),
    )
    .unwrap()
    .record;
    // flipping the guard field in the same edit does not unlock it: the rule reads the image BEFORE the edit
    let flip = run(
        &kind,
        &unit,
        &ask("note.update")
            .on(&id)
            .arg("locked", "no")
            .expecting(&seen(&unit, &id)),
    );
    let no = flip.expect_err("refused");
    assert_eq!(no.status().code(), 403);
    assert_eq!(
        no.detail(),
        "note.rule.locked",
        "the refusal names the rule's text object"
    );
    // and a rule on the proposed state sees what the edit would make
    let kind = note().ruling(
        "update",
        spec(
            "field.at-least",
            &[("name", "servings"), ("of", "proposed"), ("min", "1")],
            vec![],
        ),
        "note.rule.servings",
    );
    let unit = MemoryUnit::new();
    let id = run(&kind, &unit, &ask("note.create").arg("title", "T")).map(|a| a.record);
    assert!(id.is_ok(), "no rule on create");
    let id = id.unwrap();
    assert_eq!(
        run(
            &kind,
            &unit,
            &ask("note.update")
                .on(&id)
                .arg("servings", "0")
                .expecting(&seen(&unit, &id))
        )
        .expect_err("refused")
        .status()
        .code(),
        403
    );
    run(
        &kind,
        &unit,
        &ask("note.update")
            .on(&id)
            .arg("servings", "3")
            .expecting(&seen(&unit, &id)),
    )
    .expect("allowed");
}

#[test]
fn g4b_the_sender_comes_from_the_stamp_only() {
    let kind = note().ruling(
        "create",
        spec("sender.is-person", &[], vec![]),
        "note.rule.persons",
    );
    let unit = MemoryUnit::new();
    run(&kind, &unit, &ask("note.create").arg("title", "T")).expect("a person writes");
    let bot = run(
        &kind,
        &unit,
        &ask("note.create").arg("title", "T").by(Actor::Bot),
    );
    assert_eq!(bot.expect_err("a bot is refused").status().code(), 403);
}

#[test]
fn g4c_an_argument_may_not_name_a_fact() {
    let kind = note().ruling(
        "create",
        spec("sender.is-person", &[], vec![]),
        "note.rule.persons",
    );
    let unit = MemoryUnit::new();
    for forged in [
        "about.sender.kind",
        "about.anchor",
        "about.stored.field.title",
    ] {
        let faked = run(
            &kind,
            &unit,
            &ask("note.create")
                .arg("title", "T")
                .arg(forged, "person")
                .by(Actor::Bot),
        );
        assert_eq!(
            faked.expect_err("refused first").status().code(),
            400,
            "{forged}"
        );
    }
    assert_eq!(unit.live(), 0, "nothing was written");
    // a stored rule that names its own facts is refused when it is asked
    let own = spec(
        "field.present",
        &[
            ("name", "title"),
            ("of", "proposed"),
            ("about.proposed.field.title", "x"),
        ],
        vec![],
    );
    let kind = note().ruling("create", own, "note.rule.own");
    assert_eq!(
        run(&kind, &unit, &ask("note.create").arg("title", "T"))
            .expect_err("refused")
            .status()
            .code(),
        400
    );
}

/// A unit whose record changes between the read and the write.
struct Racy(MemoryUnit);

impl RecordUnit for Racy {
    fn get<'a>(&'a self, id: &'a str) -> Reply<'a, Option<Stored>> {
        Box::pin(async move {
            let read = self.0.get(id).await?;
            let mut other = Fields::new();
            other.insert("title".into(), vec!["Other".into()]);
            let id = read.as_ref().map(|s| s.id.clone());
            if let Some(id) = id {
                let rev = read.as_ref().map(|s| s.revision.clone()).unwrap();
                self.0
                    .write(vec![Write::on(&id, &rev, WriteKind::Update(other))])
                    .await?;
            }
            Ok(read)
        })
    }
    fn write(&self, batch: Vec<Write>) -> Reply<'_, ChangeRef> {
        self.0.write(batch)
    }
    fn purge<'a>(&'a self, id: &'a str) -> Reply<'a, ()> {
        self.0.purge(id)
    }
}

#[test]
fn g4d_a_change_between_read_and_write_is_a_conflict_never_a_pass() {
    let kind = note();
    let racy = Racy(MemoryUnit::new());
    let id = {
        let plain = ask("note.create").arg("title", "T");
        let words = record_words::<Racy>();
        let create = words.iter().find(|w| w.key() == "create").unwrap();
        now(create.run(&kind, &racy, &plain.stamped()))
            .expect("a create")
            .record
    };
    let saw = now(racy.0.get(&id)).unwrap().unwrap().revision;
    let update = ask("note.update")
        .on(&id)
        .arg("title", "Mine")
        .expecting(&saw);
    let words = record_words::<Racy>();
    let update_word = words.iter().find(|w| w.key() == "update").unwrap();
    let lost = now(update_word.run(&kind, &racy, &update.stamped()));
    assert_eq!(lost.expect_err("conflict").status().code(), 409);
    assert_eq!(
        now(racy.0.get(&id)).unwrap().unwrap().fields["title"],
        ["Other"],
        "my write did not land"
    );
}

#[test]
fn g4e_open_and_no_both_refuse_with_the_rules_text() {
    // a field the description does not have gives no fact: the rule answers Open, which refuses (fail closed)
    let open = spec(
        "field.present",
        &[("name", "nothing"), ("of", "proposed")],
        vec![],
    );
    let kind = note().ruling("create", open, "note.rule.open");
    let unit = MemoryUnit::new();
    let no = run(&kind, &unit, &ask("note.create").arg("title", "T")).expect_err("open refuses");
    assert_eq!((no.status().code(), no.detail()), (403, "note.rule.open"));
    // an unknown maker refuses too
    let kind = note().ruling(
        "create",
        spec("nobody.knows", &[], vec![]),
        "note.rule.unknown",
    );
    assert_eq!(
        run(&kind, &unit, &ask("note.create").arg("title", "T"))
            .expect_err("refused")
            .status()
            .code(),
        400
    );
    assert_eq!(unit.live(), 0);
}

#[test]
fn g4f_the_rules_need_no_link() {
    // every rule above is asked through a bus that refuses everything; one that passes shows the answer comes from the facts
    let anchor = spec("not", &[], vec![spec("record.is-anchor", &[], vec![])]);
    let kind = note().ruling("delete", anchor, "note.rule.me");
    let unit = MemoryUnit::new();
    let me = created(&kind, &unit, "Me").record;
    let other = created(&kind, &unit, "Other").record;
    unit.anchored(&me);
    let no = run(&kind, &unit, &ask("note.delete").on(&me)).expect_err("me is never deleted");
    assert_eq!((no.status().code(), no.detail()), (403, "note.rule.me"));
    run(&kind, &unit, &ask("note.delete").on(&other)).expect("another one goes");
}
