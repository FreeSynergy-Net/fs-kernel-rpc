//! The names of runs come from the source of the door (LS-2): random by default, never the process id, and a door with its
//! own source uses it for a first run and for a child.

mod guarded_profile_support;
mod guarded_support;
mod reach_support;
mod typed_support;

use crate::typed_support::keys;
use fs_kernel_interfaces::object::{Budget, DEPTH, Frame, Permit, SECONDS, STEPS};
use fs_kernel_types::Utc;
use fs_kernel_way::Caller;
use fs_rpc::{RandomRunIds, RunIds, START_COMMAND};
use guarded_profile_support::{ports, profile, start};
use guarded_support::client::run;

#[test]
fn the_default_names_are_urns_that_do_not_repeat_and_say_nothing_about_the_process() {
    let (a, b) = (RandomRunIds.next_id(), RandomRunIds.next_id());
    assert_ne!(a, b);
    for id in [a, b] {
        let uuid = id.strip_prefix("urn:fs:run:").expect("a run urn");
        let uuid = uuid::Uuid::parse_str(uuid).expect("a uuid");
        assert_eq!(uuid.get_version_num(), 4);
    }
}

#[test]
fn runs_are_named_by_the_source_of_their_door() {
    run(async {
        let lists = Permit::of(
            keys([START_COMMAND]),
            Vec::new(),
            Budget::of([(STEPS, 10), (DEPTH, 2), (SECONDS, 3600)]),
        )
        .expect("permit");
        let n = std::cell::Cell::new(0);
        let p = ports(&[("any", lists)]).with_run_ids(move || {
            n.set(n.get() + 1);
            format!("mine-{}", n.get())
        });
        let at = Utc::from_millis(0);
        let by = p
            .seat(&Caller::made_up("alice", None), None)
            .expect("a person");
        let first = p
            .start_run(&by, profile("any"), Frame::new("test", "a"), at)
            .await
            .expect("a run");
        let by = p
            .seat(&Caller::made_up("runalice", None), Some(first.clone()))
            .expect("a seat");
        let kid = p
            .start_run(&by, profile("any"), Frame::new("test", "b"), at)
            .await
            .expect("a child");
        assert_eq!((first.id(), kid.id()), ("mine-1", "mine-2"));
        assert!(start("alice", "any").id().starts_with("urn:fs:run:"));
    });
}
