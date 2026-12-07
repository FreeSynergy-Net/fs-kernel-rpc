//! ONE stamp per command: the profile of a run is asked about the very stamp the module is handed (text OM-4c, section 8.6).
//! Inside the crate, because the log of the stamps made (`seat::MADE`) exists in its tests only.
//!
//! Pattern: Test (in-process). Counter-proof (mutant): with `self.seat_clears(..)` in place of `clears_stamp(seat, &stamped)` in
//! `write` a second stamp with empty kind and activity is made and the test turns red.

use fs_interfaces::object::{Budget, Frame, Permit, Permits, ProfileRef, Reply, SECONDS, STEPS};
use fs_interfaces::owner::fake::person;
use fs_types::Utc;

use super::guarded_support::client::{ALICE, invoke_if, run};
use super::guarded_support::{CREATE, Notes, Rules};
use super::seat::MADE;
use super::{Guarded, Ports, START_COMMAND};
use crate::transport::Caller;
use fs_interfaces::module::Actor;

struct Lists;

impl Permits for Lists {
    fn permit<'a>(&'a self, _: &'a ProfileRef) -> Reply<'a, Permit> {
        let permit = Permit::of(
            [CREATE, START_COMMAND],
            Vec::new(),
            Budget::of([
                (STEPS, 10),
                (SECONDS, 3600),
                (fs_interfaces::object::DEPTH, 4),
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
        let me = Caller::new("a", None);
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
        assert_eq!(one.command(), got.command());
        assert_eq!(one.at(), got.at());
        assert_eq!(got.command().kind, "Note");
        assert_eq!(got.command().activity, "Create");
        assert_eq!(got.command().trail, *of.trail());
    });
}
