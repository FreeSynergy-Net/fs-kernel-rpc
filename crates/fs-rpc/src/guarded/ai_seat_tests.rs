//! Rows A1-A10 of the AI seat (card MCP-1, M1c): the seat the door makes when a connection NARROWS itself to an AI, held to the
//! standing profile `seat.ai.reader`, asked at step (2b) and at the read path.
//!
//! Pattern: Test double (Fake) - ports over a fixed person, the profile from shipped data (`AiReaderProfile`), the switch and
//! STOP KI as cells the test flips; the module is the recording notes module of `guarded_support`.
//! Counter-proofs (mutants, run by hand once): no gate at the call (A7b), a write let through for a listed key (A3), the
//! default marks of secrets that drop nothing (A9).

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use std::cell::Cell;
use std::rc::Rc;

use fs_kernel_interfaces::module::{Actor, ChangesQuery, Declaration, PageQuery, Refusal};
use fs_kernel_interfaces::object::ProfileRef;
use fs_kernel_interfaces::owner::fake::person;
use fs_types::Utc;

use super::guarded_support::client::{ALICE, invoke_if, run};
use super::guarded_support::{CREATE, Notes, Rules};
use super::{AiName, AiReaderProfile, Guarded, NoPermits, Ports, Seat, Shipped};
use crate::transport::Caller;
use crate::typed_support::facts;

const LIST: &str = "note.list";
const UNLISTED: &str = "note.unlisted";
const SEAL: &str = "note.seal";
const WRITE: &str = "note.set";
/// The shipped allow list of the test: the read word of the module and the wrapper's own `form.read` - and, on purpose, every
/// WRITE word too (a list gone wrong): the door must still refuse them, the profile is not the only wall.
const SHIPPED: &str = "# the allow list\nform.read\nnote.list\nnote.set\nnote.create\nchange.watch\nchange.revert\nrun.start\n";

/// The two cells of the host: the switch `fs.mcp.enabled` and STOP KI.
struct Host {
    mcp_on: Rc<Cell<bool>>,
    stop_ki: Rc<Cell<bool>>,
}

impl Host {
    fn on() -> Self {
        Self {
            mcp_on: Rc::new(Cell::new(true)),
            stop_ki: Rc::new(Cell::new(false)),
        }
    }

    fn ports(&self) -> Ports {
        let (on, stop) = (self.mcp_on.clone(), self.stop_ki.clone());
        Ports::new(
            |_: &Caller| Actor::Person,
            super::FixedPerson(person(ALICE)),
        )
        .with_permits(Shipped(
            NoPermits,
            AiReaderProfile::from_lines(SHIPPED).expect("a list"),
        ))
        .with_ai_switch(move || on.get())
        .with_stop_ki(move || stop.get())
    }
}

fn caller() -> Caller {
    Caller::new("1000", None)
}

fn name() -> AiName {
    AiName::parse("claude-strategy").expect("a name")
}

fn declaration() -> Declaration {
    let of = |key, activity| facts(key, "Note", activity);
    Declaration::of(vec![
        of(LIST, "Read").reading("list"),
        of(UNLISTED, "Read").reading("list"),
        of(SEAL, "Read").reading("list").for_people_only(),
        of(WRITE, "Update"),
        of(CREATE, "Create"),
    ])
    .expect("a declaration")
}

async fn asked(ports: &Ports, seat: &Seat, key: &str) -> Result<(), Refusal> {
    ports
        .clears_declared(seat, &declaration(), key, Utc::from_millis(0))
        .await
}

fn detail(no: Result<(), Refusal>) -> String {
    no.expect_err("refused").detail().to_owned()
}

/// The AI seat of the door `g` (made by the ports of that door).
async fn narrowed(g: &Guarded<Notes>) -> Seat {
    let ports = g.ports();
    let person = ports.seat(&caller(), None).expect("a person seat");
    ports
        .narrow_to_ai(&caller(), &person, name())
        .await
        .expect("an AI seat")
}

async fn ai_seat(host: &Host) -> (Ports, Seat) {
    let ports = host.ports();
    let person = ports.seat(&caller(), None).expect("a person seat");
    let seat = ports
        .narrow_to_ai(&caller(), &person, name())
        .await
        .expect("an AI seat");
    (ports, seat)
}

#[test]
fn a1_a_narrowed_connection_is_a_bot_of_the_connections_person_in_no_run() {
    run(async {
        let (_, seat) = ai_seat(&Host::on()).await;
        let cx = seat.context();
        assert_eq!(cx.actor(), Actor::Bot);
        assert!(!cx.in_person());
        assert_eq!(cx.person(), &person(ALICE));
        // The stamp carries the standing profile (the reserved name, which no run of a caller can carry); no module seat.
        assert_eq!(cx.run().map(ProfileRef::name), Some(super::AI_READER));
        assert!(cx.module_seat().is_none());
        assert_eq!(seat.ai().map(AiName::as_str), Some("claude-strategy"));
    });
}

#[test]
fn a2_narrowing_only_removes_rights() {
    run(async {
        let host = Host::on();
        let ports = host.ports();
        let (mine, seat) = ai_seat(&host).await;
        // Narrowing again to the same name stays narrowed; to another name is refused (no way to be somebody else).
        assert!(mine.narrow_to_ai(&caller(), &seat, name()).await.is_some());
        let other = AiName::parse("other").expect("a name");
        assert!(mine.narrow_to_ai(&caller(), &seat, other).await.is_none());
        // A seat of a module or of a run holds other rights: it never narrows into an AI seat.
        let module = ports
            .seat_attested(
                &caller(),
                None,
                Some(super::Attested::Module(
                    fs_types::CheckedName::parse("group").expect("a name"),
                )),
            )
            .expect("a module seat");
        assert!(
            ports
                .narrow_to_ai(&caller(), &module, name())
                .await
                .is_none()
        );
    });
}

#[test]
fn a3_a_write_word_is_refused_whatever_the_profile_lists() {
    run(async {
        let (ports, seat) = ai_seat(&Host::on()).await;
        for key in [WRITE, CREATE] {
            assert_eq!(detail(asked(&ports, &seat, key).await), "ai-read-only");
        }
        // The words of the wrapper that are no read: watch, revert, start a run.
        for key in ["change.watch", "change.revert", "run.start"] {
            let no = ports.clears(&seat, key, Utc::from_millis(0)).await;
            assert_eq!(detail(no), "ai-read-only", "{key}");
        }
    });
}

#[test]
fn a4_a_people_only_word_is_refused() {
    run(async {
        let (ports, seat) = ai_seat(&Host::on()).await;
        assert_eq!(detail(asked(&ports, &seat, SEAL).await), "human-only");
    });
}

#[test]
fn a5_an_unlisted_word_is_refused_and_a_listed_read_answers() {
    run(async {
        let (ports, seat) = ai_seat(&Host::on()).await;
        let no = detail(asked(&ports, &seat, UNLISTED).await);
        assert!(no.contains("seat.ai.reader"), "{no}");
        let listed = asked(&ports, &seat, LIST).await;
        assert!(listed.is_ok(), "{listed:?}");
        let read = ports.clears(&seat, "form.read", Utc::from_millis(0)).await;
        assert!(read.is_ok(), "{read:?}");
    });
}

#[test]
fn a6_a_missing_profile_gives_no_seat() {
    run(async {
        let ports = Ports::new(
            |_: &Caller| Actor::Person,
            super::FixedPerson(person(ALICE)),
        )
        .with_ai_switch(|| true)
        .with_stop_ki(|| false);
        let person = ports.seat(&caller(), None).expect("a person seat");
        assert!(
            ports
                .narrow_to_ai(&caller(), &person, name())
                .await
                .is_none()
        );
    });
}

#[test]
fn a7_the_switch_off_or_stop_ki_gives_no_seat_at_once() {
    run(async {
        let host = Host::on();
        let (ports, seat) = ai_seat(&host).await;
        let person = ports.seat(&caller(), None).expect("a person seat");
        assert!(asked(&ports, &seat, LIST).await.is_ok());
        // STOP KI pulled: the seat that exists is refused at its next call, and no new one is made.
        host.stop_ki.set(true);
        assert_eq!(detail(asked(&ports, &seat, LIST).await), "ai-off");
        assert!(
            ports
                .narrow_to_ai(&caller(), &person, name())
                .await
                .is_none()
        );
        assert!(
            ports
                .seat_attested(&caller(), None, Some(super::Attested::Ai(name())))
                .is_none()
        );
        host.stop_ki.set(false);
        assert!(asked(&ports, &seat, LIST).await.is_ok());
        // The switch off: the same.
        host.mcp_on.set(false);
        assert_eq!(detail(asked(&ports, &seat, LIST).await), "ai-off");
        assert!(
            ports
                .narrow_to_ai(&caller(), &person, name())
                .await
                .is_none()
        );
        // Nobody wired a switch: off (fail closed).
        let bare = Ports::new(|_: &Caller| Actor::Person, super::FixedPerson(person_of()));
        assert!(
            bare.seat_attested(&caller(), None, Some(super::Attested::Ai(name())))
                .is_none()
        );
    });
}

fn person_of() -> fs_types::PersonRef {
    person(ALICE)
}

/// Two notes made by the person: `note-1` and `note-2`; `note-2` is not readable (the rules refuse `form.read`).
async fn notes(ports: Ports) -> Guarded<Notes> {
    let rules = Rules::default();
    let g = Guarded::new(Notes::new(rules.clone()), ports);
    let c = g.connect(&caller());
    for text in ["one", "two"] {
        let made = invoke_if(&c, CREATE, "", &[("text", text), ("secret", "s")], "").await;
        assert!(!made.failed, "{made:?}");
    }
    rules.unreadable.lock().unwrap().push("note-2".to_owned());
    g
}

fn query() -> PageQuery {
    let mut q = PageQuery::default();
    "notes@1.0.0".clone_into(&mut q.form);
    q
}

#[test]
fn a8_a_read_the_rules_refuse_is_not_shown() {
    run(async {
        let host = Host::on();
        let g = notes(host.ports()).await;
        let seat = narrowed(&g).await;
        let conn = g.conn(Some(Rc::new(seat)));
        let page = conn.read_page(query()).await.expect("a page");
        let ids: Vec<&str> = page.records.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["note-1"]);
    });
}

#[test]
fn a9_a_secret_field_is_dropped_and_said_hidden() {
    run(async {
        let host = Host::on();
        let marks = |form: &str, path: &str| form == "notes@1.0.0" && path == "text";
        let g = notes(host.ports().with_secret_marks(marks)).await;
        let seat = narrowed(&g).await;
        let page = g
            .conn(Some(Rc::new(seat)))
            .read_page(query())
            .await
            .expect("a page");
        let record = page.records.first().expect("a record");
        assert!(record.values.iter().all(|v| v.path != "text"), "{record:?}");
        assert!(record.hidden.iter().any(|h| h.path == "text"), "{record:?}");
    });
}

#[test]
fn a10_no_marks_wired_drops_every_value_of_an_ai_seat() {
    run(async {
        let host = Host::on();
        let g = notes(host.ports()).await;
        let seat = narrowed(&g).await;
        let page = g
            .conn(Some(Rc::new(seat)))
            .read_page(query())
            .await
            .expect("a page");
        assert!(page.records.iter().all(|r| r.values.is_empty()));
    });
}

#[test]
fn a11_the_raw_reads_other_than_a_word_are_refused() {
    run(async {
        let host = Host::on();
        let g = notes(host.ports()).await;
        let seat = narrowed(&g).await;
        let conn = g.conn(Some(Rc::new(seat)));
        let no = conn.read_blob("note-1", "text").await.expect_err("refused");
        assert_eq!(no.detail(), "ai-read-only");
        let no = conn
            .changes(ChangesQuery::default())
            .await
            .expect_err("refused");
        assert_eq!(no.detail(), "ai-read-only");
    });
}

#[test]
fn a12_a_write_over_the_wire_door_never_reaches_the_module() {
    run(async {
        let host = Host::on();
        let g = notes(host.ports()).await;
        let seat = narrowed(&g).await;
        let client = g.connect_seat(Some(Rc::new(seat)));
        let before = g.core().applied.borrow().len();
        let made = invoke_if(&client, CREATE, "", &[("text", "x")], "").await;
        assert!(made.failed, "{made:?}");
        let changed = invoke_if(&client, "note.set", "note-1", &[("text", "x")], "").await;
        assert!(changed.failed, "{changed:?}");
        assert_eq!(g.core().applied.borrow().len(), before);
    });
}

#[test]
fn a13_for_the_same_person_an_ai_seat_sees_what_the_persons_own_seat_sees() {
    use super::guarded_support::client::BOB;
    run(async {
        let host = Host::on();
        // No field is secret here: only the rules of the module decide what is hidden.
        let g = notes(host.ports().with_secret_marks(|_: &str, _: &str| false)).await;
        // `note-2` belongs to somebody else: its secret is hidden from the person, so from the AI seat too.
        g.core()
            .rules
            .owners
            .lock()
            .unwrap()
            .insert("note-2".to_owned(), person(BOB));
        g.core().rules.unreadable.lock().unwrap().clear();
        let shown = |page: fs_kernel_interfaces::module::Page| -> Vec<(String, Vec<String>)> {
            page.records
                .iter()
                .map(|r| {
                    (
                        r.id.clone(),
                        r.values.iter().map(|v| v.path.clone()).collect(),
                    )
                })
                .collect()
        };
        let own = g.ports().seat(&caller(), None).expect("a person seat");
        let mine = shown(
            g.conn(Some(Rc::new(own)))
                .read_page(query())
                .await
                .expect("page"),
        );
        let seat = narrowed(&g).await;
        let ai = shown(
            g.conn(Some(Rc::new(seat)))
                .read_page(query())
                .await
                .expect("page"),
        );
        assert_eq!(ai, mine);
        // The person's own note shows its secret, the other one does not: the test sees both sides.
        assert!(mine[0].1.iter().any(|p| p == "secret"), "{mine:?}");
        assert!(mine[1].1.iter().all(|p| p != "secret"), "{mine:?}");
    });
}
