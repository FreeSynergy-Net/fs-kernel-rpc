//! "A person" at `OsUserIsPerson` (S-7): only the id of the user that runs the service, never any id that merely looks like
//! one. In both link modes.
//!
//! Pattern: Test (in-process, one `LocalSet` per test).

mod guarded_support;
mod reach_support;
mod typed_support;

use crate::typed_support::{key, kind};
use std::rc::Rc;

use fs_kernel_interfaces::object::{Command, Dispatch};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_way::Caller;
use fs_rpc::{OsUserIsPerson, Ports, own_user_id};
use guarded_support::client::{ALICE, invoke_if, run};
use guarded_support::held::Held;
use guarded_support::{CREATE, Notes, Rules};

fn door() -> Held<Notes> {
    let ports = Ports::new(OsUserIsPerson, |_: &Caller| Some(person(ALICE)));
    Held::new(Notes::new(Rules::default()), ports)
}

/// What a connection of `id` may write, over the capability and over the linked link.
async fn writes(id: &str) -> (bool, bool) {
    let g = door();
    let caller = Caller::made_up(id, None);
    let wired = g.connect(&caller);
    let wired = !invoke_if(&wired, CREATE, "", &[("text", "x")], "")
        .await
        .failed;
    let seat = g.ports().seat(&caller, None).expect("a seat");
    let linked = g.linked(Some(Rc::new(seat)));
    let command = Command::new(kind("Note"), "Create", &key(CREATE)).arg("text", "x");
    (wired, linked.send(command).await.is_ok())
}

#[test]
fn only_the_user_of_the_service_is_a_person() {
    run(async {
        let me = own_user_id().expect("the system says who runs the test");
        assert_eq!(writes(&me).await, (true, true));
        let other = format!("{me}1");
        for id in ["in-process", "alice", "S-1-5-21-1", other.as_str(), ""] {
            assert_eq!(writes(id).await, (false, false), "{id}");
        }
    });
}
