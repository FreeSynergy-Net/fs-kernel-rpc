//! A `sees` parameter over a `FormSource` capability, in BOTH link modes of it: no proof travels there (until OE-2), so
//! only a record of an own kind is shown, at the own read door. The proofs of a linked link: `guarded/proofs`.
//!
//! Pattern: Test; one body of assertions for both ways to reach the wrapper (`Link`).
#![cfg(unix)]

mod guarded_support;
#[path = "guarded_support/link.rs"]
mod link;
mod reach_support;
mod typed_support;

use crate::typed_support::facts;
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::{Actor, Declaration};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_way::Caller;
use fs_rpc::Ports;
use fs_rpc::handled::ReadForms;
use guarded_support::client::{ALICE, BOB, args, run};
use guarded_support::held::Held;
use guarded_support::{CREATE, Notes, Rules, SET};
use link::BOTH;

/// The notes, whose `note.set` declares that `target` names an object the caller must see.
fn world(who: &'static str) -> Held<Notes> {
    let mut notes = Notes::new(Rules::default());
    notes.declared = Declaration::of(vec![
        facts(CREATE, "Note", "Create"),
        facts(SET, "Note", "Update").seeing("target", "kind"),
    ])
    .expect("the declaration");
    let ports = Ports::new(
        |_: &Caller| Actor::Person,
        move |_: &Caller| Some(person(who)),
    );
    Held::new(notes, ports)
}

fn showing(who: &'static str) -> Held<Notes> {
    world(who).provable("Note", &ReadForms::new("notes@1.0.0", "notes@1.0.0"))
}

/// One write: `None` = it went through, else status and kind of the refusal.
async fn send(
    c: &form_source::Client,
    command: &str,
    list: &[(&str, &str)],
) -> Option<(u16, String)> {
    let mut req = c.invoke_if_request();
    req.get().set_command(command);
    if command == SET {
        req.get().set_record("note-1");
    }
    args(&mut req, list);
    let r = req.send().promise.await.unwrap();
    let a = r.get().unwrap();
    let p = a.get_problem().unwrap();
    a.get_failed()
        .then(|| (p.get_status(), p.get_type().unwrap().to_string().unwrap()))
}

fn not_shown() -> (u16, String) {
    (403, "form-source-not-shown".to_owned())
}

/// An object of another module, or a record the own read door does not show, never reaches `apply`.
#[test]
fn what_is_not_shown_never_reaches_apply() {
    run(async {
        for link in BOTH {
            let g = showing(ALICE);
            let (c, _keep) = link.open(&g, None).await;
            assert_eq!(send(&c, CREATE, &[]).await, None, "{link:?}");
            for list in [
                &[("target", "other-1"), ("kind", "Task")][..],
                &[("target", "note-9"), ("kind", "Note")],
                &[("target", "note-1")],
                &[("target", "note-1"), ("kind", "")],
                &[("target", " "), ("kind", "Note")],
            ] {
                assert_eq!(
                    send(&c, SET, list).await,
                    Some(not_shown()),
                    "{link:?} {list:?}"
                );
            }
            assert_eq!(g.core().sent.borrow().len(), 1, "{link:?}: only the create");
        }
    });
}

/// An own record needs no proof, and no value is nothing to see.
#[test]
fn an_own_record_or_no_value_passes() {
    run(async {
        for link in BOTH {
            let g = showing(ALICE);
            let (c, _keep) = link.open(&g, None).await;
            assert_eq!(send(&c, CREATE, &[]).await, None, "{link:?}");
            for list in [
                &[("target", "note-1"), ("kind", "Note")][..],
                &[("text", "x"), ("kind", "Note")],
                &[("target", ""), ("text", "y")],
            ] {
                assert_eq!(send(&c, SET, list).await, None, "{link:?} {list:?}");
            }
            assert_eq!(g.core().sent.borrow().len(), 4, "{link:?}");
        }
    });
}

/// A module that named no record form for its kind shows nothing of it.
#[test]
fn an_own_kind_without_a_record_form_is_not_shown() {
    run(async {
        for link in BOTH {
            let g = world(ALICE);
            let (c, _keep) = link.open(&g, None).await;
            assert_eq!(send(&c, CREATE, &[]).await, None, "{link:?}");
            let list = [("target", "note-1"), ("kind", "Note")];
            assert_eq!(send(&c, SET, &list).await, Some(not_shown()), "{link:?}");
        }
    });
}

/// The rules come first: who may not send the command learns that, not whether the object is shown.
#[test]
fn the_rules_refuse_before_sees_is_looked_at() {
    run(async {
        for link in BOTH {
            let g = showing(BOB);
            let (c, _keep) = link.open(&g, None).await;
            let got = send(&c, SET, &[("target", "other-1")]).await;
            assert_eq!(got.as_ref().map(|(status, _)| *status), Some(403));
            assert_ne!(got, Some(not_shown()), "{link:?}");
        }
    });
}
