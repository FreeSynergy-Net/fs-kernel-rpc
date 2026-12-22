//! The read words of `records.read` at the door: rows R1-R6 of the OM-4 cut, over the linked link and over the wire.
//!
//! Pattern: Scenario test over the Protection Proxy (`words_support` is the fake module).
#![allow(clippy::result_large_err, clippy::wildcard_imports)] // `Refusal` is the contract's own value

mod guarded_support;
mod reach_support;
mod typed_support;
mod words_support;

use fs_kernel_interfaces::module::RevisionToken;
use fs_kernel_interfaces::module::{Actor, Applied, Invocation, Page, PageQuery, Refusal, StepRef};
use fs_kernel_interfaces::object::{ConditionSpec, Dispatch, Keyed};
use fs_kernel_rights::{KindSet, RecordKinds};
use fs_kernel_types::CheckedName;
use fs_kernel_way::Caller;
use fs_rpc::handled::ReadWord;
use fs_rpc::{NeighbourRead, NoPermits, Ports, ProviderName};
use guarded_support::client::{connect, invoke_if, run};
use words_support::*;

#[test]
fn get_has_one_answer_for_everything_it_does_not_show() {
    run(async {
        let g = people(ports());
        let (owner, second) = (link(&g, "owner"), link(&g, "second"));
        let found = send(&owner, get("struck"))
            .await
            .expect("the owner sees it");
        assert_eq!(
            (found.record.as_str(), found.text.as_str()),
            ("struck", "people-found")
        );
        let by_argument = send(&owner, with(asked("people.get"), &[("id", "ada")])).await;
        assert_eq!(by_argument.expect("found").record, "ada");
        // Struck by `form.read`, refused for the command, refused as a scope by the module, not there, a record of
        // another id than the module answers: the same refusal.
        let no = send(&second, get("nobody")).await.expect_err("not there");
        assert_eq!(
            (no.kind().key(), no.status().code()),
            ("unknown-record", 404)
        );
        for id in ["struck", "locked", "stranger", "swapped"] {
            assert_eq!(send(&second, get(id)).await.expect_err(id), no, "{id}");
        }
    });
}

#[test]
fn list_and_search_count_only_what_the_page_gives() {
    run(async {
        let g = people(ports());
        let (owner, second) = (link(&g, "owner"), link(&g, "second"));
        let text = |done: Applied| done.text;
        let all = send(&owner, asked("people.list")).await.map(text);
        assert_eq!(all.expect("a list"), "people-list:4");
        let cut = send(&second, asked("people.list")).await.map(text);
        assert_eq!(cut.expect("a list"), "people-list:3");
        let search = |t: &str| with(asked("people.search"), &[("text", t)]);
        let hit = send(&owner, search("grace")).await.map(text);
        assert_eq!(hit.expect("a search"), "people-search:1");
        // A hidden name and a struck record are found by nobody who is not given them (R3).
        for (hidden, other) in [("grace", "zzz"), ("stan", "zzz")] {
            let real = send(&second, search(hidden)).await.expect("a search");
            let unreal = send(&second, search(other)).await.expect("a search");
            assert_eq!(real, unreal, "{hidden}");
        }
    });
}

#[test]
fn a_read_word_takes_only_its_own_arguments() {
    run(async {
        let g = people(ports());
        let owner = link(&g, "owner");
        let mut expecting = get("ada");
        expecting.expect = RevisionToken::from_wire_text("1");
        let mut stepping = asked("people.list");
        stepping.step = Some(StepRef::new("r", "s"));
        let mut about = asked("people.list");
        about.record = Some("ada".to_owned());
        let bad = [
            // The door's bound of a record name, before anything is looked up.
            get(&"x".repeat(300)),
            expecting,
            stepping,
            about,
            asked("people.get"),
            with(get("ada"), &[("id", "ada")]),
            with(asked("people.list"), &[("cursor", "1")]),
            with(asked("people.list"), &[("limit", "many")]),
            with(asked("people.list"), &[("limit", "1"), ("limit", "2")]),
            asked("people.search"),
            with(asked("people.search"), &[("text", "  ")]),
            with(asked("people.search"), &[("text", &"x".repeat(9000))]),
        ];
        for what in bad {
            let no = send(&owner, what.clone()).await.expect_err("refused");
            assert_eq!(no.kind().key(), "bad-arguments", "{what:?}");
        }
        // A kind the maker did not name, and a kind without a search leaf, stay unsupported.
        let no = send(&owner, asked("pets.list"))
            .await
            .expect_err("not readable");
        assert_eq!((no.kind().key(), no.status().code()), ("unsupported", 501));
        let mute = link(&mute(ports()), "owner");
        let search = with(asked("people.search"), &[("text", "a")]);
        let no = send(&mute, search).await.expect_err("no leaf");
        assert_eq!((no.kind().key(), no.status().code()), ("unsupported", 501));
    });
}

#[test]
fn a_bot_without_a_profile_and_a_neighbour_send_no_read_word() {
    struct People;
    impl RecordKinds for People {
        fn kind_of(&self, _: &str) -> Option<fs_kernel_types::KindName> {
            Some(kind())
        }
    }
    run(async {
        let bots = Ports::new(|_: &Caller| Actor::Bot, person_of);
        let bot = link(&people(bots), "owner");
        let list = send(&bot, asked("people.list")).await;
        assert_eq!(list.expect_err("no profile").kind().key(), "forbidden");
        let no = send(&bot, get("ada")).await.expect_err("no profile");
        assert_eq!(no, send(&bot, get("nobody")).await.expect_err("no profile"));
        let published = KindSet::of([kind()]);
        let g = people(ports().with_permits(NeighbourRead(NoPermits)))
            .publishes(published.clone(), People);
        let holder = ProviderName::parse("test.tasks").expect("a provider");
        let neighbour = g.reader(&holder, &published, &Caller::made_up("owner", None));
        let sent = neighbour.send(command(get("ada"))).await;
        assert_eq!(
            sent.err().map(|no| no.detail().to_owned()).as_deref(),
            Some("read-only")
        );
    });
}

#[test]
fn the_wire_answers_as_the_linked_link_does() {
    run(async {
        let mut g = people(ports());
        let second = connect(&mut g, "second");
        let found = invoke_if(&second, "people.get", "ada", &[], "").await;
        assert_eq!((found.failed, found.text.as_str()), (false, "people-found"));
        let struck = invoke_if(&second, "people.get", "struck", &[], "").await;
        let absent = invoke_if(&second, "people.get", "nobody", &[], "").await;
        assert!(struck.failed && absent.failed);
        assert_eq!((struck.kind, struck.status), (absent.kind, absent.status));
        let one = invoke_if(&second, "people.list", "", &[("limit", "1")], "").await;
        assert_eq!(one.text, "people-list:1:more");
        let stranger = connect(&mut g, "unknown");
        assert!(
            invoke_if(&stranger, "people.list", "", &[], "")
                .await
                .failed
        );
    });
}

/// RW-T1: a record the rules refuse costs the same asks as one that is not there, so the time does not tell them apart.
#[test]
fn get_reads_the_page_whatever_the_rules_say() {
    run(async {
        let g = people(ports());
        let second = link(&g, "second");
        for id in ["nobody", "locked"] {
            pages_asked();
            rules_asked();
            let no = send(&second, get(id)).await.expect_err(id);
            assert_eq!(no.kind().key(), "unknown-record", "{id}");
            assert_eq!(pages_asked(), [id], "{id}");
            assert!(rules_asked().iter().any(|r| r == id), "{id}");
        }
    });
}

/// A word written against 0.6.0 (only `answer`) is handed nothing it cannot see: the default of `answer_for` refuses.
#[test]
fn an_old_read_word_fails_closed_on_anything_but_a_bare_command() {
    struct Old;
    impl Keyed for Old {
        fn key(&self) -> &'static str {
            "old"
        }
    }
    impl ReadWord for Old {
        fn query(
            &self,
            _: &fs_rpc::handled::ReadForms,
            _: &Invocation,
        ) -> Result<PageQuery, Refusal> {
            Ok(PageQuery::default())
        }
        fn answer(&self, _: &Invocation, _: &Page) -> Result<Applied, Refusal> {
            Ok(Applied::default())
        }
    }
    let mut bare = PageQuery::default();
    "tiles@1.0.0".clone_into(&mut bare.form);
    let plain = asked("people.old");
    let answered = |what: &Invocation, query: &PageQuery| {
        let done = Old.answer_for(what, query, &Page::default());
        done.map(|_| ())
            .map_err(|no| (no.kind().key().to_owned(), no.status().code()))
    };
    assert_eq!(answered(&plain, &bare), Ok(()));
    let mut record = plain.clone();
    record.record = Some("ada".to_owned());
    let mut expecting = plain.clone();
    expecting.expect = RevisionToken::from_wire_text("1");
    let mut stepping = plain.clone();
    stepping.step = Some(StepRef::new("r", "s"));
    let argument = with(plain.clone(), &[("text", "a")]);
    let mut scoped = bare.clone();
    "ada".clone_into(&mut scoped.scope);
    let mut limited = bare.clone();
    limited.limit = 1;
    let filtered = bare.clone().only(ConditionSpec::default());
    let refused = Err(("unsupported".to_owned(), 501));
    for what in [record, expecting, stepping, argument] {
        assert_eq!(answered(&what, &bare), refused, "{what:?}");
    }
    for query in [scoped, limited, filtered] {
        assert_eq!(answered(&plain, &query), refused, "{query:?}");
    }
}

/// The read words name the type of their kind in the ask, so a module that serves one form key for two types answers the
/// right one.
#[test]
fn the_read_words_ask_for_the_type_of_their_kind() {
    run(async {
        let g = people(ports());
        let owner = link(&g, "owner");
        let _ = types_asked();
        send(&owner, get("ada")).await.expect("found");
        send(&owner, asked("people.list")).await.expect("a list");
        let types = types_asked();
        assert_ne!(types, [], "the module was asked");
        assert!(
            types.iter().all(|t| t.as_deref() == Some("Person")),
            "{types:?}"
        );
    });
}
