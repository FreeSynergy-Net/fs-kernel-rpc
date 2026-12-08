//! T1-T6 of the cut `module-kit` §7, and the form of a refusal code.
//!
//! Pattern: Scenario test over a table + counter-proof (extras that would let everything through).

use std::sync::{Arc, Mutex};

use fs_interfaces::module::{
    Actor, Ask, Caller, Connection, Context, HiddenReason, READ_COMMAND, REVERT_COMMAND,
    RightsRules, START_COMMAND, Verdict, WATCH_COMMAND,
};
use fs_interfaces::owner::fake::{person, sample};
use fs_kernel_rights::{
    CommandSet, FieldRef, InstallationOwner, NO_CONNECTION, NOT_A_PERSON, NOT_THE_OWNER, Nothing,
    OnlyCommands, OwnerExtra, OwnerOnly, READ_ONLY, RefusalCode,
};
use fs_kernel_rights::{
    KeptRecord, KindSet, KindsBroken, PublishedRead, RecordKinds, check_record_kinds,
};
use fs_types::{CheckedName, KindName, PersonRef, Utc};

/// The words of the door, commands of a module and one nobody declares.
const KEYS: [&str; 8] = [
    READ_COMMAND,
    WATCH_COMMAND,
    REVERT_COMMAND,
    START_COMMAND,
    "me.create",
    "profile.create",
    "profile.delete",
    "no.such-command",
];

fn stranger() -> PersonRef {
    person("urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e10")
}

fn caller() -> Caller {
    Caller::Connection {
        system_id: "1000".into(),
        system_name: None,
    }
}

/// A context on a living connection (the returned `Connection` keeps it alive).
fn context(actor: Actor, who: PersonRef) -> (Context, Connection) {
    let connection = Connection::new();
    let cx = Context::from_connection(caller(), actor, who).over(&connection);
    (cx, connection)
}

fn may(rules: &dyn RightsRules, who: &Context, command: &str) -> Verdict {
    rules.may(&Ask::new(who, command, Some("r1"), Utc::from_millis(0)))
}

fn hidden(rules: &dyn RightsRules, who: &Context) -> Option<HiddenReason> {
    rules.hidden(who, "r1", "name")
}

/// Every key and the field answer `code` (`None` = allowed, nothing hidden).
fn answers(rules: &dyn RightsRules, who: &Context, code: Option<&str>) {
    let verdict = code.map_or(Verdict::Allow, Verdict::deny);
    for key in KEYS {
        assert_eq!(may(rules, who, key), verdict, "{key}");
    }
    assert_eq!(hidden(rules, who), code.map(|_| HiddenReason::NoRight));
}

/// T1: the rows of today's `PersonRules`, written out with their codes as text.
#[test]
fn t1_owner_only_answers_like_the_person_rules() {
    let rules = OwnerOnly::new(sample());
    let (me, _a) = context(Actor::Person, sample());
    let (bot, _b) = context(Actor::Bot, sample());
    let (other, _c) = context(Actor::Person, stranger());
    let (other_bot, _d) = context(Actor::Bot, stranger());
    answers(&rules, &me, None);
    answers(&rules, &bot, Some("not-a-person"));
    answers(&rules, &other, Some("not-the-owner"));
    answers(&rules, &other_bot, Some("not-a-person"));
    // Without a record the answer is the same.
    let ask = Ask::new(&me, "me.create", None, Utc::from_millis(0));
    assert_eq!(rules.may(&ask), Verdict::Allow);
}

#[test]
fn t2_a_bot_with_the_owners_reference_is_no_person() {
    let rules = OwnerOnly::new(sample());
    let (bot, _b) = context(Actor::Bot, sample());
    assert_eq!(bot.person(), &sample());
    answers(&rules, &bot, Some(NOT_A_PERSON.as_str()));
}

#[test]
fn t3_without_a_living_connection_nothing_passes() {
    let rules = OwnerOnly::new(sample());
    let never = Context::from_connection(caller(), Actor::Person, sample());
    answers(&rules, &never, Some(NO_CONNECTION.as_str()));
    let (ended, connection) = context(Actor::Person, sample());
    answers(&rules, &ended, None);
    drop(connection);
    answers(&rules, &ended, Some("no-connection"));
}

#[test]
fn t4_another_person_is_not_the_owner() {
    let rules = OwnerOnly::new(sample());
    let (other, _c) = context(Actor::Person, stranger());
    answers(&rules, &other, Some(NOT_THE_OWNER.as_str()));
    assert_eq!(hidden(&rules, &other), Some(HiddenReason::NoRight));
}

/// Pattern: Test double - an extra that never has anything against anyone: the most a child can "allow".
struct AllowEverything;

impl OwnerExtra for AllowEverything {
    fn refuse(&self, _: &Ask<'_>) -> Option<RefusalCode> {
        None
    }
    fn hide(&self, _: &Context, _: &FieldRef<'_>) -> Option<HiddenReason> {
        None
    }
}

/// Pattern: Test double (Spy) - panics when asked: the child must not be asked about somebody who is not the owner.
struct NeverAsked;

impl OwnerExtra for NeverAsked {
    fn refuse(&self, _: &Ask<'_>) -> Option<RefusalCode> {
        panic!("asked before the owner check allowed")
    }
    fn hide(&self, _: &Context, _: &FieldRef<'_>) -> Option<HiddenReason> {
        panic!("asked before the owner check allowed")
    }
}

#[test]
fn t5_no_extra_lifts_a_refusal() {
    let (bot, _b) = context(Actor::Bot, sample());
    let never = Context::from_connection(caller(), Actor::Person, sample());
    let (other, _c) = context(Actor::Person, stranger());
    let lax = OwnerOnly::extended(sample(), AllowEverything);
    let spy = OwnerOnly::extended(sample(), NeverAsked);
    // A list of every key lifts nothing either.
    let all = OwnerOnly::extended(sample(), OnlyCommands::new(CommandSet::of(KEYS)));
    for rules in [&lax as &dyn RightsRules, &spy, &all] {
        answers(rules, &bot, Some("not-a-person"));
        answers(rules, &never, Some("no-connection"));
        answers(rules, &other, Some("not-the-owner"));
    }
}

/// Pattern: Test double - an extra that refuses one command and hides one field.
struct Locked;

impl OwnerExtra for Locked {
    fn refuse(&self, ask: &Ask<'_>) -> Option<RefusalCode> {
        (ask.command == "profile.delete")
            .then(|| RefusalCode::parse("locked"))
            .flatten()
    }
    fn hide(&self, _: &Context, at: &FieldRef<'_>) -> Option<HiddenReason> {
        (at.is_on("r1") && at.is_named("name")).then_some(HiddenReason::Sensitive)
    }
}

/// T5, the other side: what the extra adds reaches the answer for the owner, and only there.
#[test]
fn t5_an_extra_adds_its_refusal_for_the_owner() {
    let rules = OwnerOnly::extended(sample(), Locked);
    let (me, _a) = context(Actor::Person, sample());
    assert_eq!(may(&rules, &me, "profile.delete"), Verdict::deny("locked"));
    assert_eq!(may(&rules, &me, "me.create"), Verdict::Allow);
    assert_eq!(hidden(&rules, &me), Some(HiddenReason::Sensitive));
    assert_eq!(rules.hidden(&me, "r2", "name"), None);
    assert_eq!(rules.hidden(&me, "r1", "note"), None);
    let (other, _c) = context(Actor::Person, stranger());
    assert_eq!(hidden(&rules, &other), Some(HiddenReason::NoRight));
    let nothing = OwnerOnly::extended(sample(), Nothing);
    answers(&nothing, &me, None);
}

/// T6: as the capture service today - the owner reads, nobody writes.
#[test]
fn t6_only_the_listed_commands_pass() {
    let reads = CommandSet::of([READ_COMMAND, WATCH_COMMAND, "capture.list"]);
    let rules = OwnerOnly::extended(sample(), OnlyCommands::new(reads));
    let (me, _a) = context(Actor::Person, sample());
    for key in [READ_COMMAND, WATCH_COMMAND, "capture.list"] {
        assert_eq!(may(&rules, &me, key), Verdict::Allow, "{key}");
    }
    for key in [
        "capture.take",
        "capture.delete",
        REVERT_COMMAND,
        "capture.list.all",
        "capture",
        "",
    ] {
        assert_eq!(may(&rules, &me, key), Verdict::deny("read-only"), "{key}");
    }
    assert_eq!(hidden(&rules, &me), None);
    let (other, _c) = context(Actor::Person, stranger());
    assert_eq!(
        may(&rules, &other, "capture.take"),
        NOT_THE_OWNER.verdict(),
        "the owner check comes first"
    );
    let none = OwnerOnly::extended(sample(), OnlyCommands::new(CommandSet::default()));
    assert_eq!(may(&none, &me, READ_COMMAND), READ_ONLY.verdict());
}

#[test]
fn a_refusal_code_is_a_code_and_no_sentence() {
    for good in ["locked", "not-the-owner", "e2"] {
        assert_eq!(
            RefusalCode::parse(good).map(RefusalCode::as_str),
            Some(good)
        );
    }
    let longest = "a234567890123456789012345678901234567890123456789012345678901234";
    assert!(RefusalCode::parse(longest).is_some());
    let too_long = "a2345678901234567890123456789012345678901234567890123456789012345";
    for bad in [
        "", "-a", "a-", "a--b", "A", "no right", "ä", "a_b", too_long,
    ] {
        assert_eq!(RefusalCode::parse(bad), None, "{bad}");
    }
}

/// Pattern: Test double (shared state) - the `Owner` of the module `person`: reserved at the start, settled at the birth.
#[derive(Clone)]
struct Settling(Arc<Mutex<PersonRef>>);

impl Settling {
    fn settle(&self, stored: PersonRef) {
        *self.0.lock().expect("not poisoned") = stored;
    }
}

impl InstallationOwner for Settling {
    fn person(&self) -> PersonRef {
        self.0.lock().expect("not poisoned").clone()
    }
}

/// K1 of the review: a connection opened before the owner settled on another anchor is refused afterwards.
#[test]
fn k1_a_context_opened_before_settle_is_refused_afterwards() {
    let source = Settling(Arc::new(Mutex::new(sample())));
    let plain = OwnerOnly::new(source.clone());
    let spy = OwnerOnly::extended(source.clone(), NeverAsked);
    let (before, _a) = context(Actor::Person, sample());
    let (early, _b) = context(Actor::Person, stranger());
    answers(&plain, &before, None);
    answers(&plain, &early, Some("not-the-owner"));

    source.settle(stranger());

    answers(&plain, &before, Some("not-the-owner"));
    answers(&spy, &before, Some("not-the-owner"));
    let (after, _c) = context(Actor::Person, stranger());
    answers(&plain, &after, None);
    // The source changes who the owner is, nothing else.
    let (bot, _d) = context(Actor::Bot, stranger());
    answers(&plain, &bot, Some("not-a-person"));
    let untied = Context::from_connection(caller(), Actor::Person, stranger());
    answers(&plain, &untied, Some("no-connection"));
}

/// CO-3: a bot reads a record of a published kind and nothing else; no command passes.
#[test]
fn published_read_opens_the_read_of_a_published_kind_only() {
    struct ByName;
    impl RecordKinds for ByName {
        fn kind_of(&self, record: &str) -> Option<KindName> {
            KindName::parse(record).ok()
        }
    }
    let offers = KindSet::of([KindName::parse("Offer").expect("a kind")]);
    let rules = PublishedRead::new(offers, ByName, OwnerOnly::new(sample()));
    let (bot, alive) = context(Actor::Bot, sample());
    let ask = |command, record| rules.may(&Ask::new(&bot, command, record, Utc::from_millis(0)));
    assert_eq!(ask(READ_COMMAND, Some("Offer")), Verdict::Allow);
    for (command, record) in [
        (READ_COMMAND, Some("Source")),
        (READ_COMMAND, None),
        (WATCH_COMMAND, Some("Offer")),
        ("offer.add", Some("Offer")),
    ] {
        assert!(!ask(command, record).is_allowed(), "{command} {record:?}");
    }
    assert!(rules.hidden(&bot, "Source", "name").is_some());
    drop(alive);
    assert!(!ask(READ_COMMAND, Some("Offer")).is_allowed(), "ended");
}

/// Kit rows RK1, RK2: an id names one kind, and the module says that kind or none.
#[test]
fn the_record_kinds_kit_refuses_a_shared_id_and_a_wrong_kind() {
    struct AllOffers;
    impl RecordKinds for AllOffers {
        fn kind_of(&self, _: &str) -> Option<KindName> {
            KindName::parse("Offer").ok()
        }
    }
    let kept = |id: &str, kind: &str| KeptRecord::new(id, KindName::parse(kind).expect("a kind"));
    let good = [kept("a", "Offer"), kept("b", "Offer")];
    assert_eq!(check_record_kinds(&AllOffers, &good), Ok(()));
    let shared = [kept("a", "Offer"), kept("a", "Source")];
    assert_eq!(
        check_record_kinds(&AllOffers, &shared),
        Err(KindsBroken::TwoKinds(kept("a", "Source")))
    );
    let wrong = [kept("s", "Source")];
    assert_eq!(
        check_record_kinds(&AllOffers, &wrong),
        Err(KindsBroken::OtherKind(kept("s", "Source")))
    );
}
