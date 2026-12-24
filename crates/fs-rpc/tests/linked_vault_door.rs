//! `Start::vault_door`: made by the composition root alone; without its word, and in every linked root today, it is the Null Object.
//!
//! Pattern: Test (in-process; the makers are test doubles that ask the door of their start value with a person's stamp).

mod guarded_support;
mod linked_support;
mod reach_support;
mod typed_support;

use std::rc::Rc;

use fs_kernel_interfaces::module::Actor;
use fs_kernel_interfaces::vault::conformance::{Sender, sender_stamp};
use fs_kernel_interfaces::vault::{NoVaultAccess, VaultReason};
use fs_kernel_types::Utc;
use fs_kernel_way::Caller;
use fs_rpc::{Start, hold_linked};
use linked_support::{composition, maker, registry, source};

fn person_stamp() -> fs_kernel_interfaces::object::Stamped {
    sender_stamp(Sender::Person, Utc::from_millis(0))
}

#[test]
fn a_start_nobody_gave_a_door_has_the_null_object_even_for_a_person() {
    guarded_support::client::run(async {
        let start = Start::new(unused_data(), |_: &Caller| Actor::Person);
        let no = start
            .vault_door()
            .list(&person_stamp())
            .await
            .expect_err("refused");
        assert_eq!(no.reason(), VaultReason::NoAccess);
    });
}

#[test]
fn the_root_can_hand_a_door_only_through_with_vault_door() {
    guarded_support::client::run(async {
        let door: Rc<dyn fs_kernel_interfaces::vault::VaultAccess> = Rc::new(NoVaultAccess);
        let start = Start::new(unused_data(), |_: &Caller| Actor::Person).with_vault_door(door);
        assert!(start.vault_door().list(&person_stamp()).await.is_err());
    });
}

/// Every module of a linked root, the source of persons and the ones after it, is made with the Null Object.
#[test]
fn every_linked_module_is_made_with_the_null_object() {
    let (a, seen_a) = source();
    let (b, seen_b) = maker("b", &["a"]);
    let root = composition().as_os_user(fs_kernel_way::Caller::made_up("4711", None));
    drop(hold_linked(root, registry(vec![a, b])).unwrap());
    assert_eq!(*seen_a.vault_door_gives_nothing.lock().unwrap(), Some(true));
    assert_eq!(*seen_b.vault_door_gives_nothing.lock().unwrap(), Some(true));
}

/// A private data folder for a test that never opens it.
fn unused_data() -> fs_kernel_trusted_path::PrivateDataDir {
    fs_kernel_trusted_path::PrivateDataDir::prepare(
        tempfile::tempdir().unwrap().path(),
        &fs_rpc::host_folder_check(),
    )
    .unwrap()
}
