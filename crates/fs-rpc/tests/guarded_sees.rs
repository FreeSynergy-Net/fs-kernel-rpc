//! A declared `sees` is refused until the door redeems proofs (review of the door, M-1), in BOTH link modes.
//!
//! Pattern: Test; one body of assertions for both ways to reach the wrapper (`Link`).
#![cfg(unix)]

mod guarded_support;
#[path = "guarded_support/link.rs"]
mod link;

use fs_interfaces::formsource_capnp::form_source;
use fs_interfaces::module::{Actor, CommandFacts, Declaration};
use fs_interfaces::owner::fake::person;
use fs_rpc::{Caller, Ports};
use guarded_support::client::{ALICE, BOB, args, run};
use guarded_support::held::Held;
use guarded_support::{CREATE, Notes, Rules, SET};
use link::BOTH;

/// The notes, whose `note.set` declares that `target` names an object the caller must see.
fn world(who: &'static str) -> Held<Notes> {
    let mut notes = Notes::new(Rules::default());
    notes.declared = Declaration::of(vec![
        CommandFacts::new(CREATE, "Note", "Create"),
        CommandFacts::new(SET, "Note", "Update").seeing("target", "kind"),
    ])
    .expect("the declaration");
    let ports = Ports::new(
        |_: &Caller| Actor::Person,
        move |_: &Caller| Some(person(who)),
    );
    Held::new(notes, ports)
}

/// One write: `None` = it went through, else status, kind and detail of the refusal.
async fn send(
    c: &form_source::Client,
    command: &str,
    list: &[(&str, &str)],
) -> Option<(u16, String, String)> {
    let mut req = c.invoke_if_request();
    req.get().set_command(command);
    if command == SET {
        req.get().set_record("note-1");
    }
    args(&mut req, list);
    let r = req.send().promise.await.unwrap();
    let a = r.get().unwrap();
    let p = a.get_problem().unwrap();
    a.get_failed().then(|| {
        (
            p.get_status(),
            p.get_type().unwrap().to_string().unwrap(),
            p.get_detail().unwrap().to_string().unwrap(),
        )
    })
}

/// A value in a `sees` parameter never reaches `apply`: nobody has redeemed a proof for it.
#[test]
fn a_sees_parameter_with_a_value_is_unsupported() {
    run(async {
        for link in BOTH {
            let g = world(ALICE);
            let (c, _keep) = link.open(&g, None).await;
            assert_eq!(send(&c, CREATE, &[]).await, None, "{link:?}");
            let refused = Some((501, "form-source-unsupported".to_owned(), "sees".to_owned()));
            // One value; a blank one is a value; an empty first entry does not cover a second one.
            for list in [
                &[("target", "other-1"), ("kind", "Note")][..],
                &[("target", " ")],
                &[("target", ""), ("target", "other-1")],
            ] {
                assert_eq!(send(&c, SET, list).await, refused, "{link:?} {list:?}");
            }
            assert_eq!(g.core().sent.borrow().len(), 1, "{link:?}: only the create");
        }
    });
}

/// No value, nothing to see: an absent or empty `sees` parameter passes, whatever the other arguments hold.
#[test]
fn an_empty_or_absent_sees_parameter_passes() {
    run(async {
        for link in BOTH {
            let g = world(ALICE);
            let (c, _keep) = link.open(&g, None).await;
            assert_eq!(send(&c, CREATE, &[]).await, None, "{link:?}");
            for list in [
                &[("text", "x"), ("kind", "Note")][..],
                &[("target", ""), ("text", "y")],
            ] {
                assert_eq!(send(&c, SET, list).await, None, "{link:?} {list:?}");
            }
            assert_eq!(g.core().sent.borrow().len(), 3, "{link:?}");
        }
    });
}

/// The rules come first: who may not send the command learns that, not that the door lacks `sees`.
#[test]
fn the_rules_refuse_before_sees_is_looked_at() {
    run(async {
        for link in BOTH {
            let g = world(BOB);
            let (c, _keep) = link.open(&g, None).await;
            let got = send(&c, SET, &[("target", "other-1")]).await;
            assert_eq!(got.map(|(status, ..)| status), Some(403), "{link:?}");
        }
    });
}
