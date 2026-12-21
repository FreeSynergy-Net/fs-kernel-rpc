//! Shared helpers of the AI seat rows: the host cells, the shipped allow list, the notes door.
//!
//! Pattern: Test double (Fake) + Object Mother - ports over a fixed person; the switch and STOP KI are cells the test flips.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use std::cell::Cell;
use std::rc::Rc;

use fs_kernel_interfaces::module::{Actor, Declaration, PageQuery, Refusal};
use fs_kernel_interfaces::owner::fake::person;
use fs_types::Utc;

use super::guarded_support::client::{ALICE, invoke_if};
use super::guarded_support::{CREATE, Notes, Rules};
use super::{AiName, AiReaderProfile, Guarded, NoPermits, Ports, Seat, Shipped};
use crate::handled::ReadForms;
use crate::transport::Caller;
use crate::typed_support::facts;

pub(super) const LIST: &str = "note.list";
pub(super) const UNLISTED: &str = "note.unlisted";
pub(super) const SEAL: &str = "note.seal";
pub(super) const WRITE: &str = "note.set";
/// The shipped allow list of the test: the read word of the module (NOT `form.read`, which opens every form) - and, on purpose, every
/// WRITE word too (a list gone wrong): the door must still refuse them, the profile is not the only wall.
pub(super) const SHIPPED: &str =
    "# the allow list\nnote.list\nnote.set\nnote.create\nchange.watch\nchange.revert\nrun.start\n";

/// The two cells of the host: the switch `fs.mcp.enabled` and STOP KI.
pub(super) struct Host {
    pub(super) mcp_on: Rc<Cell<bool>>,
    pub(super) stop_ki: Rc<Cell<bool>>,
}

impl Host {
    pub(super) fn on() -> Self {
        Self {
            mcp_on: Rc::new(Cell::new(true)),
            stop_ki: Rc::new(Cell::new(false)),
        }
    }

    pub(super) fn ports(&self) -> Ports {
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

pub(super) fn caller() -> Caller {
    Caller::new("1000", None)
}

pub(super) fn name() -> AiName {
    AiName::parse("claude-strategy").expect("a name")
}

pub(super) fn declaration() -> Declaration {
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

pub(super) async fn asked(ports: &Ports, seat: &Seat, key: &str) -> Result<(), Refusal> {
    ports
        .clears_declared(seat, &declaration(), key, Utc::from_millis(0))
        .await
}

pub(super) fn detail(no: Result<(), Refusal>) -> String {
    no.expect_err("refused").detail().to_owned()
}

/// The AI seat of the door `g` (made by the ports of that door).
pub(super) async fn narrowed(g: &Guarded<Notes>) -> Seat {
    let ports = g.ports();
    let person = ports.seat(&caller(), None).expect("a person seat");
    ports
        .narrow_to_ai(&caller(), &person, name())
        .await
        .expect("an AI seat")
}

pub(super) async fn ai_seat(host: &Host) -> (Ports, Seat) {
    let ports = host.ports();
    let person = ports.seat(&caller(), None).expect("a person seat");
    let seat = ports
        .narrow_to_ai(&caller(), &person, name())
        .await
        .expect("an AI seat");
    (ports, seat)
}

pub(super) fn person_of() -> fs_types::PersonRef {
    person(ALICE)
}

/// Two notes made by the person: `note-1` and `note-2`; `note-2` is not readable (the rules refuse `form.read`).
pub(super) async fn notes(ports: Ports) -> Guarded<Notes> {
    let rules = Rules::default();
    let kind = ReadForms::new("notes@1.0.0", "notes@1.0.0");
    let g = Guarded::new(Notes::new(rules.clone()), ports).readable("Note", &kind);
    let c = g.connect(&caller());
    for text in ["one", "two"] {
        let made = invoke_if(&c, CREATE, "", &[("text", text), ("secret", "s")], "").await;
        assert!(!made.failed, "{made:?}");
    }
    rules.unreadable.lock().unwrap().push("note-2".to_owned());
    g
}

pub(super) fn query() -> PageQuery {
    let mut q = PageQuery::default();
    "notes@1.0.0".clone_into(&mut q.form);
    q
}
