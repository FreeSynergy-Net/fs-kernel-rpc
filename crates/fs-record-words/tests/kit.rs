//! The kit rows of the shared write words: a sheet-only kind, the same five words, the six security rows of step 0 (G4 a-f).
//! Pattern: Conformance kit - every row runs the words as an implementor of the host would, on the in-memory unit.
#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use std::future::Future;
use std::pin::pin;
use std::task::{Context as Poll, Waker};

use fs_kernel_interfaces::module::{
    Actor, Applied, Caller, ChangeRef, Context, Refusal, RevisionToken, Value,
};
use fs_kernel_interfaces::object::{
    CheckedName, Command, CommandKey, ConditionSpec, KindName, Reply, Stamped,
};
use fs_record_words::{Fields, MemoryUnit, RecordUnit, ResolvedKind, Stored, Write, record_words};
use fs_types::{BasicType, BasicValue, FieldDescription, TypeDescription, Utc};

fn now<T>(future: impl Future<Output = T>) -> T {
    match pin!(future).poll(&mut Poll::from_waker(Waker::noop())) {
        std::task::Poll::Ready(done) => done,
        std::task::Poll::Pending => panic!("a word on the memory unit never waits"),
    }
}

fn who(actor: Actor) -> Context {
    let caller = Caller::Connection {
        system_id: "1000".into(),
        system_name: None,
    };
    let person = fs_types::PersonRef {
        id: fs_types::Reference::parse("https://example.net/people/ada").unwrap(),
        art: fs_types::PersonArt::Person,
        abzug: None,
    };
    Context::from_connection(caller, actor, person)
}

fn spec(kind: &str, args: &[(&str, &str)], parts: Vec<ConditionSpec>) -> ConditionSpec {
    let mut s = ConditionSpec::default();
    s.kind = kind.into();
    s.args = args.iter().map(|(p, t)| Value::new(p, t)).collect();
    s.parts = parts;
    s
}

/// A sheet-only kind: no module code, only data.
fn note() -> ResolvedKind {
    let description = TypeDescription::new("Note", "notes", "as2:Note", "Note")
        .field(FieldDescription::new("title", BasicType::Text).required())
        .field(FieldDescription::new("servings", BasicType::Integer))
        .field(FieldDescription::new("locked", BasicType::Text))
        .field(
            FieldDescription::new("steps", BasicType::Reference)
                .multiple()
                .target("Note"),
        );
    let mut kind = ResolvedKind::new(description).owning("steps");
    for word in ["create", "update", "delete", "restore", "purge"] {
        kind = kind.joining(word);
    }
    kind
}

struct Ask<'a> {
    command: &'a str,
    record: Option<&'a str>,
    args: Vec<(&'a str, &'a str)>,
    expect: Option<&'a str>,
    actor: Actor,
}

fn ask<'a>(command: &'a str) -> Ask<'a> {
    Ask {
        command,
        record: None,
        args: Vec::new(),
        expect: None,
        actor: Actor::Person,
    }
}

impl<'a> Ask<'a> {
    fn on(mut self, id: &'a str) -> Self {
        self.record = Some(id);
        self
    }
    fn arg(mut self, path: &'a str, text: &'a str) -> Self {
        self.args.push((path, text));
        self
    }
    fn expecting(mut self, revision: &'a str) -> Self {
        self.expect = Some(revision);
        self
    }
    fn by(mut self, actor: Actor) -> Self {
        self.actor = actor;
        self
    }
    fn stamped(&self) -> Stamped {
        let key = CommandKey::parse(self.command).expect("a command key");
        let mut command = Command::new(KindName::parse("Note").unwrap(), "Update", &key);
        for (path, text) in &self.args {
            command = command.arg(path, text);
        }
        if let Some(id) = self.record {
            command = command.on(id);
        }
        command.what.expect = self.expect.and_then(RevisionToken::from_wire_text);
        command.stamped_by_connection(who(self.actor), Utc::from_millis(0))
    }
    /// Run the word named after the last part of the command (`note.create` -> `create`).
    fn run_on<U: RecordUnit + ?Sized + 'static>(
        &self,
        kind: &ResolvedKind,
        unit: &U,
    ) -> Result<Applied, Refusal> {
        let key = self
            .command
            .rsplit_once('.')
            .map_or(self.command, |(_, w)| w);
        let words = record_words::<U>();
        let word = words.iter().find(|w| w.key() == key).expect("a word");
        now(word.run(kind, unit, &self.stamped()))
    }
}

fn run(kind: &ResolvedKind, unit: &MemoryUnit, asked: &Ask<'_>) -> Result<Applied, Refusal> {
    asked.run_on(kind, unit)
}

fn created(kind: &ResolvedKind, unit: &MemoryUnit, title: &str) -> Applied {
    run(kind, unit, &ask("note.create").arg("title", title)).expect("a create")
}

/// The revision of the record as the caller saw it.
fn seen(unit: &MemoryUnit, id: &str) -> String {
    stored(unit, id).expect("there").revision
}

fn stored(unit: &MemoryUnit, id: &str) -> Option<Stored> {
    now(unit.get(id)).expect("the unit answers")
}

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
                    .write(vec![Write::on(
                        &id,
                        &rev,
                        fs_record_words::WriteKind::Update(other),
                    )])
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
