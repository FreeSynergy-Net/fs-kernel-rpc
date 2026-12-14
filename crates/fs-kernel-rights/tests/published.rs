//! `PublishedRead` and the kit of `RecordKinds`.
//!
//! Pattern: Scenario test over a table.

use fs_interfaces::decision::{Decide, Ruling};
use fs_interfaces::module::{
    Actor, Allowed, Ask, Caller, Connection, Context, Denied, READ_COMMAND, RightsRules, Verdict,
    WATCH_COMMAND,
};
use fs_interfaces::owner::fake::sample;
use fs_kernel_rights::{
    KeptRecord, KindSet, KindsBroken, OwnerOnly, PublishedRead, RecordKinds, check_record_kinds,
};
use fs_types::{CheckedName, KindName, PersonRef, Utc};

/// The yes of the rules.
fn yes() -> Verdict {
    Ruling::Yes(Allowed::new())
}

/// The no with `code`.
fn no(code: &str) -> Verdict {
    Ruling::No(Denied::parse(code).expect("a reason code"))
}

/// A context on a living connection (the returned `Connection` keeps it alive).
fn context(actor: Actor, who: PersonRef) -> (Context, Connection) {
    let connection = Connection::new();
    let caller = Caller::Connection {
        system_id: "1000".into(),
        system_name: None,
    };
    let cx = Context::from_connection(caller, actor, who).over(&connection);
    (cx, connection)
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
    let ask = |command, record| rules.decide(&Ask::new(&bot, command, record, Utc::from_millis(0)));
    assert_eq!(ask(READ_COMMAND, Some("Offer")), yes());
    for (command, record) in [
        (READ_COMMAND, Some("Source")),
        (READ_COMMAND, None),
        (WATCH_COMMAND, Some("Offer")),
        ("offer.add", Some("Offer")),
    ] {
        assert!(
            !ask(command, record).granted().is_some(),
            "{command} {record:?}"
        );
    }
    assert!(rules.hidden(&bot, "Source", "name").is_some());
    drop(alive);
    assert!(
        !ask(READ_COMMAND, Some("Offer")).granted().is_some(),
        "ended"
    );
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
