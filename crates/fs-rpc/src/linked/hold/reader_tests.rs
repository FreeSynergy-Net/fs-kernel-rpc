//! Who gets a read link: only the holders the PUBLISHER lists, and of those only the kinds both sides name (SECURITY).
//!
//! Pattern: Test double (Fake) - one publishing door (`Notes`, kinds `Note` and `Extra`), the router the root fills for a
//! holder (`neighbours_of`), asked by `page` and `send`. Counter-proofs (mutants, run by hand, see the report of the
//! change): the list ignored; the list asked with the wrong holder; `reads` replaced by the published kinds (union); a
//! default list that allows every holder; `is_empty` filter dropped; the listed link made read-write.

use crate::typed_support::{key, kind};
use fs_kernel_interfaces::module::kinds;
use fs_kernel_interfaces::module::{PageQuery, Refusal};
use fs_kernel_interfaces::object::{Command, Dispatch, Router};
use fs_kernel_rights::{KindSet, RecordKinds};
use fs_kernel_types::{CheckedName, KindName};

use super::Living;
use super::links::neighbours_of;
use crate::guarded::guarded_support::{CREATE, Notes, Rules};
use crate::{FixedPerson, Guarded, NeighbourRead, NoPermits, Ports, ReaderList, Stop, Underway};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_way::Caller;

use crate::guarded::guarded_support::client::ALICE;

struct AllNotes;

impl RecordKinds for AllNotes {
    fn kind_of(&self, _: &str) -> Option<KindName> {
        Some(kind("Note"))
    }
}

fn kinds(names: &[&str]) -> KindSet {
    KindSet::of(names.iter().map(|n| kind(n)))
}

/// The publisher `notes`, publishing `Note` and `Extra`, listing `readers`.
fn publisher(readers: ReaderList) -> Vec<Living> {
    let ports = Ports::new(
        |_: &Caller| fs_kernel_interfaces::module::Actor::Person,
        FixedPerson(person(ALICE)),
    )
    .with_permits(NeighbourRead(NoPermits));
    let mut notes = Notes::new(Rules::default());
    notes.provider = "notes";
    let door = Guarded::new(notes, ports)
        .publishes(kinds(&["Note", "Extra"]), AllNotes)
        .readable_by(readers);
    vec![Living {
        key: "notes".to_owned(),
        module: Box::new(door),
        stop: Stop::new(),
        underway: Underway::new(),
    }]
}

fn list(names: &[&str]) -> ReaderList {
    ReaderList::parse(names.iter().copied()).expect("provider names")
}

fn router_of(holder: &str, reads: &[&str], living: &[Living]) -> Router {
    let caller = Caller::made_up("1000", None);
    neighbours_of(holder, &["notes"], &kinds(reads), living, &caller).expect("a router")
}

/// Whether `kind` is routed (a page of it is answered, or refused for another reason than "no such kind").
async fn routed(router: &Router, kind_word: &str) -> bool {
    match router.page(&kind(kind_word), PageQuery::default()).await {
        Ok(_) => true,
        Err(no) => no != Refusal::saying(&kinds::UNKNOWN_KIND, kind_word),
    }
}

/// THE core test: a holder that declared what it reads but is not listed gets no link, and sees nothing.
#[tokio::test(flavor = "current_thread")]
async fn an_unlisted_holder_gets_no_reader() {
    let living = publisher(list(&["group"]));
    let router = router_of("intruder", &["Note", "Extra"], &living);
    assert!(!routed(&router, "Note").await);
    assert!(!routed(&router, "Extra").await);
}

#[tokio::test(flavor = "current_thread")]
async fn a_listed_holder_gets_exactly_the_kinds_both_sides_name() {
    let living = publisher(list(&["group"]));
    // The holder reads Note and Other; the publisher publishes Note and Extra: only Note is in both.
    let router = router_of("group", &["Note", "Other"], &living);
    assert!(routed(&router, "Note").await);
    assert!(!routed(&router, "Extra").await, "published, not read");
    assert!(!routed(&router, "Other").await, "read, not published");
}

#[tokio::test(flavor = "current_thread")]
async fn an_empty_list_is_nobody() {
    for readers in [ReaderList::NONE, ReaderList::default(), list(&[])] {
        let living = publisher(readers);
        for holder in ["group", "notes", "intruder"] {
            let router = router_of(holder, &["Note"], &living);
            assert!(!routed(&router, "Note").await, "{holder}");
        }
    }
}

#[tokio::test(flavor = "current_thread")]
async fn a_publisher_that_names_no_list_is_read_by_nobody() {
    // `Guarded::publishes` alone, as every maker before the list.
    let ports = Ports::new(
        |_: &Caller| fs_kernel_interfaces::module::Actor::Person,
        FixedPerson(person(ALICE)),
    )
    .with_permits(NeighbourRead(NoPermits));
    let door =
        Guarded::new(Notes::new(Rules::default()), ports).publishes(kinds(&["Note"]), AllNotes);
    let living = vec![Living {
        key: "notes".to_owned(),
        module: Box::new(door),
        stop: Stop::new(),
        underway: Underway::new(),
    }];
    let router = router_of("group", &["Note"], &living);
    assert!(!routed(&router, "Note").await);
}

#[tokio::test(flavor = "current_thread")]
async fn the_listed_reader_stays_read_only() {
    let living = publisher(list(&["group"]));
    let router = router_of("group", &["Note"], &living);
    let sent = router
        .send(Command::new(kind("Note"), "Create", &key(CREATE)))
        .await;
    assert_eq!(
        sent.err().map(|no| no.detail().to_owned()).as_deref(),
        Some("read-only")
    );
}

#[tokio::test(flavor = "current_thread")]
async fn another_holder_reads_nothing_of_the_listed_ones_link() {
    // `group` is listed and `other` is not: each gets its OWN router, and the unlisted one stays empty even when both
    // are filled from the same living modules.
    let living = publisher(list(&["group"]));
    let group = router_of("group", &["Note"], &living);
    let other = router_of("other", &["Note"], &living);
    assert!(routed(&group, "Note").await);
    assert!(!routed(&other, "Note").await);
    assert!(
        other
            .send(Command::new(kind("Note"), "Create", &key(CREATE)))
            .await
            .is_err()
    );
}

#[test]
fn the_list_is_parsed_whole_or_not_at_all() {
    assert!(ReaderList::parse(["group", "not a name"]).is_err());
    assert!(ReaderList::parse(["group", ""]).is_err());
    let readers = list(&["group", "planning", "group"]);
    assert_eq!(readers.iter().count(), 2);
    let group = crate::ProviderName::parse("group").expect("a name");
    assert!(readers.allows(&group));
    assert!(!ReaderList::NONE.allows(&group));
    assert!(ReaderList::NONE.is_empty());
}

#[test]
fn a_list_matches_the_whole_name_only() {
    let readers = list(&["group"]);
    for other in ["groups", "grou", "Group", "group.x"] {
        let name = crate::ProviderName::parse(other).expect("a name");
        assert!(!readers.allows(&name), "{other}");
    }
}

/// The door alone, without the composition root: `Readable::reader_for` asks the door's own list.
fn bare_door(readers: ReaderList, readers_first: bool) -> Guarded<Notes> {
    let ports = Ports::new(
        |_: &Caller| fs_kernel_interfaces::module::Actor::Person,
        FixedPerson(person(ALICE)),
    )
    .with_permits(NeighbourRead(NoPermits));
    let door = Guarded::new(Notes::new(Rules::default()), ports);
    if readers_first {
        door.readable_by(readers)
            .publishes(kinds(&["Note"]), AllNotes)
    } else {
        door.publishes(kinds(&["Note"]), AllNotes)
            .readable_by(readers)
    }
}

fn holder(name: &str) -> crate::ProviderName {
    crate::ProviderName::parse(name).expect("a name")
}

#[tokio::test(flavor = "current_thread")]
async fn the_door_gives_a_listed_holder_a_reader_and_an_unlisted_one_nothing() {
    use crate::Readable as _;
    let door = bare_door(list(&["group"]), false);
    let caller = Caller::made_up("1000", None);
    let listed = door.reader_for(&holder("group"), &kinds(&["Note"]), &caller);
    assert!(!listed.is_empty());
    // The listed holder is answered by the module (any refusal it gives is the module's, not the door's `forbidden`).
    let answered = listed.page(&kind("Note"), PageQuery::default()).await;
    assert!(answered.is_ok() || answered.is_err_and(|no| !no.is(kinds::FORBIDDEN)));
    for name in ["intruder", "groups", "notes"] {
        let reader = door.reader_for(&holder(name), &kinds(&["Note"]), &caller);
        assert!(reader.is_empty(), "{name}");
        let page = reader.page(&kind("Note"), PageQuery::default()).await;
        assert!(page.is_err_and(|no| no.is(kinds::FORBIDDEN)), "{name}");
        let sent = reader
            .send(Command::new(kind("Note"), "Create", &key(CREATE)))
            .await;
        assert!(sent.is_err(), "{name}");
    }
}

#[tokio::test(flavor = "current_thread")]
async fn the_door_with_no_list_gives_nobody_a_reader() {
    use crate::Readable as _;
    let door = bare_door(ReaderList::NONE, false);
    let reader = door.reader_for(
        &holder("group"),
        &kinds(&["Note"]),
        &Caller::made_up("1000", None),
    );
    assert!(reader.is_empty());
    assert!(
        reader
            .page(&kind("Note"), PageQuery::default())
            .await
            .is_err()
    );
}

#[test]
fn readable_by_and_publishes_keep_the_list_in_both_orders() {
    for readers_first in [true, false] {
        let door = bare_door(list(&["group", "planning"]), readers_first);
        assert_eq!(
            *door.reader_list(),
            list(&["group", "planning"]),
            "{readers_first}"
        );
    }
}
