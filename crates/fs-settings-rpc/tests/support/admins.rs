//! What an instance service needs since its writes go through `fs_settings::Admin` (PR-5b): the key declared, the lock right.
//!
//! Pattern: Test double (a `LockRightsOfSeat` that grants every seat, for transports that name made-up callers).

use std::sync::Arc;

use fs_settings::{
    Catalog, Declaration, GrantedLockRights, GroupId, Kind, LockGrant, LockRights, Value,
};
use fs_settings_rpc::{LockRightsOfSeat, SettingsService};

/// Every seat that may write at all holds the lock right.
pub struct AnyAdmin;

impl LockRightsOfSeat for AnyAdmin {
    fn rights(
        &self,
        _: &fs_kernel_interfaces::module::Context,
        _: Option<&fs_kernel_types::PersonRef>,
    ) -> Arc<dyn LockRights> {
        Arc::new(GrantedLockRights(LockGrant::InstanceAdmin))
    }
}

/// `svc` knows `fs.look.style` as `kind`.
pub fn declaring<S: ?Sized, I: ?Sized>(
    mut svc: SettingsService<S, I>,
    kind: Kind,
    default: Value,
) -> SettingsService<S, I> {
    svc.catalog = Catalog::of(vec![Declaration::new(
        super::key("fs.look.style"),
        kind,
        default,
        GroupId::new("look").unwrap(),
    )])
    .unwrap();
    svc
}

/// `fs.look.style` as a number.
pub fn numbers<S: ?Sized, I: ?Sized>(svc: SettingsService<S, I>) -> SettingsService<S, I> {
    declaring(svc, Kind::Whole { min: 0, max: 100 }, Value::Whole(0))
}

/// `fs.look.style` as a text.
pub fn texts<S: ?Sized, I: ?Sized>(svc: SettingsService<S, I>) -> SettingsService<S, I> {
    declaring(
        svc,
        Kind::Text { max_chars: 40 },
        Value::Text(String::new()),
    )
}
