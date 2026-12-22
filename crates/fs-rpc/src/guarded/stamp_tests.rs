//! ONE stamp per command: the profile of a run is asked about the very stamp the module is handed (text OM-4c, section 8.6).
//! Inside the crate, because the log of the stamps made (`seat::MADE`) exists in its tests only.
//!
//! Pattern: Test (in-process). Counter-proof (mutant): with `self.seat_clears(..)` in place of `clears_stamp(seat, &stamped)` in
//! `write` a second stamp, for another word, is made and the test turns red.

use crate::typed_support::{facts, keys, kind};
use fs_kernel_interfaces::module::kinds;
use fs_kernel_interfaces::object::Keyed as _;
use fs_kernel_interfaces::object::{
    Budget, Frame, Permit, Permits, ProfileRef, Reply, SECONDS, STEPS,
};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_types::CheckedName as _;
use fs_kernel_types::Utc;

use super::guarded_support::client::{ALICE, invoke_if, run};
use super::guarded_support::{CREATE, Notes, Rules, SET, declaration};
use super::seat::MADE;
use super::{Guarded, Ports, READ_COMMAND, REVERT_COMMAND, START_COMMAND, WATCH_COMMAND};
use fs_kernel_interfaces::module::{Actor, Declaration, Refusal};
use fs_kernel_way::Caller;

struct Lists;

impl Permits for Lists {
    fn permit<'a>(&'a self, _: &'a ProfileRef) -> Reply<'a, Permit> {
        let permit = Permit::of(
            keys([CREATE, START_COMMAND]),
            Vec::new(),
            Budget::of([
                (STEPS, 10),
                (SECONDS, 3600),
                (fs_kernel_interfaces::object::DEPTH, 4),
            ]),
        );
        Box::pin(std::future::ready(Ok(permit.expect("a permit"))))
    }
}

#[test]
fn one_command_makes_one_stamp_and_the_module_gets_it() {
    run(async {
        let ports = Ports::new(|_: &Caller| Actor::Person, |_: &Caller| Some(person(ALICE)))
            .with_permits(Lists);
        let g = Guarded::new(Notes::new(Rules::default()), ports);
        let me = Caller::made_up("a", None);
        let by = g.ports().seat(&me, None).expect("seat");
        let of = g
            .ports()
            .start_run(
                &by,
                ProfileRef::named("any").expect("a name"),
                Frame::new("w", "i"),
                Utc::from_millis(0),
            )
            .await
            .expect("started");
        let c = g.connect_run(&me, &of);
        MADE.with_borrow_mut(Vec::clear);
        assert!(!invoke_if(&c, CREATE, "", &[("text", "x")], "").await.failed);

        let made = MADE.with_borrow(Clone::clone);
        assert_eq!(made.len(), 1, "one stamp for one command");
        let sent = g.core().sent.borrow();
        let (one, got) = (&made[0], &sent[0]);
        // `Command` has no equality (it can carry proofs): every other part of it.
        let (a, b) = (one.command(), got.command());
        assert_eq!(
            (&a.kind, &a.activity, &a.what, &a.trail),
            (&b.kind, &b.activity, &b.what, &b.trail)
        );
        assert!(a.proofs.is_empty() && b.proofs.is_empty());
        assert_eq!(one.at(), got.at());
        assert_eq!(got.command().kind, kind("Note"));
        assert_eq!(got.command().activity, "Create");
        assert_eq!(got.command().trail, *of.trail());
    });
}

/// A seat of a run under [`Lists`] and the guarded notes it belongs to.
async fn run_seat() -> (Guarded<Notes>, std::rc::Rc<super::Run>) {
    let ports = Ports::new(|_: &Caller| Actor::Person, |_: &Caller| Some(person(ALICE)))
        .with_permits(Lists);
    let g = Guarded::new(Notes::new(Rules::default()), ports);
    let by = g
        .ports()
        .seat(&Caller::made_up("a", None), None)
        .expect("seat");
    let of = g
        .ports()
        .start_run(
            &by,
            ProfileRef::named("any").expect("a name"),
            Frame::new("w", "i"),
            Utc::from_millis(0),
        )
        .await
        .expect("started");
    (g, of)
}

fn made() -> Vec<(String, String, String)> {
    MADE.with_borrow(|made| {
        made.iter()
            .map(|s| {
                let c = s.command();
                (
                    c.what.command.clone(),
                    c.kind.as_str().to_owned(),
                    c.activity.clone(),
                )
            })
            .collect()
    })
}

/// The wrapper's own words are stamped from its ONE declaration; a key that is none of them is not served.
#[test]
fn the_wrappers_own_words_are_stamped_from_its_declaration() {
    run(async {
        let (g, of) = run_seat().await;
        let seat = g
            .ports()
            .seat(&Caller::made_up("a", None), Some(of))
            .expect("seat");
        MADE.with_borrow_mut(Vec::clear);
        for word in [READ_COMMAND, WATCH_COMMAND, REVERT_COMMAND, START_COMMAND] {
            // Listed by the profile or not: the stamp is made before the profile is asked.
            let _ = g.ports().clears(&seat, word, Utc::from_millis(0)).await;
        }
        let want = [
            (READ_COMMAND, "Form", "View"),
            (WATCH_COMMAND, "Change", "Follow"),
            (REVERT_COMMAND, "Change", "Undo"),
            (START_COMMAND, "Run", "Create"),
        ]
        .map(|(a, b, c)| (a.to_owned(), b.to_owned(), c.to_owned()));
        assert_eq!(made(), want);
        let no = g.ports().clears(&seat, CREATE, Utc::from_millis(0)).await;
        assert_eq!(no.expect_err("no own word").kind().key(), "unknown-command");
        assert_eq!(made().len(), 4, "no stamp for it");
    });
}

/// The door of a module's own contract: kind and activity of the module's declaration; undeclared is not served.
#[test]
fn a_contract_door_takes_the_module_declaration_or_serves_nothing() {
    run(async {
        let (g, _) = run_seat().await;
        let person = g
            .ports()
            .seat(&Caller::made_up("a", None), None)
            .expect("seat");
        let declared = declaration();
        let at = Utc::from_millis(0);
        MADE.with_borrow_mut(Vec::clear);
        let ports = g.ports();
        assert!(
            ports
                .clears_declared(&person, &declared, CREATE, at)
                .await
                .is_ok()
        );
        for key in ["note.nowhere", READ_COMMAND] {
            let no = ports.clears_declared(&person, &declared, key, at).await;
            assert_eq!(
                no.expect_err("not declared").kind().key(),
                "unknown-command",
                "{key}"
            );
        }
        assert_eq!(
            made(),
            [(CREATE.to_owned(), "Note".to_owned(), "Create".to_owned())]
        );
    });
}

/// This door gets no arguments and no proofs: a command with a `sees` parameter is not served, the one beside it is.
#[test]
fn a_contract_door_serves_no_command_that_must_see() {
    run(async {
        let (g, _) = run_seat().await;
        let person = g
            .ports()
            .seat(&Caller::made_up("a", None), None)
            .expect("seat");
        let declared = Declaration::of(vec![
            facts(CREATE, "Note", "Create"),
            facts(SET, "Note", "Update").seeing("target", "kind"),
        ])
        .expect("declared");
        let (ports, at) = (g.ports(), Utc::from_millis(0));
        let no = ports.clears_declared(&person, &declared, SET, at).await;
        assert_eq!(no, Err(Refusal::saying(&kinds::UNSUPPORTED, "")));
        let yes = ports.clears_declared(&person, &declared, CREATE, at).await;
        assert_eq!(yes, Ok(()));
    });
}
