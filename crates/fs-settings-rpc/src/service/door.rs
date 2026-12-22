//! The door between the wire and a storage port: what the SEAT of a connection may read, watch and write. Asked on the target,
//! before anything is read or changed; no storage port is served raw.
//!
//! Pattern: Guard (one door per connection, holding its seat) + Strategy ([`LockRightsOfSeat`]: who holds the lock right).
//! The rule itself is the contract's (`refuse_profile_write`: a person outside a run), not a rule of this crate.

use std::sync::Arc;

use fs_kernel_interfaces::module::Context;
use fs_kernel_interfaces::object::refuse_profile_write;
use fs_rpc::Ports;
use fs_settings::{
    Actor, GrantedLockRights, LockGrant, LockRights, NoLockRights, SettingCode, keys,
};
use fs_kernel_types::{PersonRef, Utc};

use crate::Coded;

/// The `cause` of `no-right` while the service does not know whose it is: nobody changes anything until a start with an owner.
pub const OWNER_UNKNOWN: &str = "owner-not-known-yet";

/// Pattern: Strategy - the lock right of the instance layer a seat holds (asked only after the seat may write at all).
pub trait LockRightsOfSeat: Send + Sync {
    /// The rights of `who`; `owner` is the person this service belongs to (`None`: unknown).
    fn rights(&self, who: &Context, owner: Option<&PersonRef>) -> Arc<dyn LockRights>;
}

/// Pattern: Null Object that fails closed - nobody holds the lock right. The default.
#[derive(Clone, Copy, Debug, Default)]
pub struct NobodyLocks;

impl LockRightsOfSeat for NobodyLocks {
    fn rights(&self, _: &Context, _: Option<&PersonRef>) -> Arc<dyn LockRights> {
        Arc::new(NoLockRights)
    }
}

/// Pattern: Strategy - the person who runs the instance service is its administrator, nobody else. Chosen on purpose by the
/// host (`SettingsService::new_os_user_is_person`); later the answer of fs-access.
#[derive(Clone, Copy, Debug, Default)]
pub struct OwnerIsAdmin;

impl LockRightsOfSeat for OwnerIsAdmin {
    fn rights(&self, who: &Context, owner: Option<&PersonRef>) -> Arc<dyn LockRights> {
        if owns(who, owner) {
            Arc::new(GrantedLockRights(LockGrant::InstanceAdmin))
        } else {
            Arc::new(NoLockRights)
        }
    }
}

fn owns(who: &Context, owner: Option<&PersonRef>) -> bool {
    owner.is_some_and(|o| o.id == who.person().id)
}

fn no_right(what: &str) -> Coded<SettingCode> {
    Coded::new(SettingCode::NoRight).with_text(keys::KEY, what)
}

/// The seat of one connection at this service.
pub(crate) struct Door {
    pub(crate) cx: Context,
    pub(crate) owner: Option<PersonRef>,
    /// The seat itself: step (2b) is asked on it, and the connection of `cx` lives exactly as long as a capability of it.
    pub(crate) seat: std::rc::Rc<fs_rpc::Seat>,
}

impl Door {
    /// Step (2b) for a read or a watch, as at the form door ([`Ports::clears`]): a run reads only what its permit lists, a bot
    /// without a run reads nothing (`no-right`, naming the command).
    pub(crate) async fn clears(
        &self,
        ports: &Ports,
        command: &str,
        at: Utc,
    ) -> Result<(), Coded<SettingCode>> {
        ports
            .clears(&self.seat, command, at)
            .await
            .map_err(|_| no_right(command))
    }

    /// How the seat READS: as a person only a person outside a run; everything else is filtered like a bot.
    pub(crate) fn view(&self) -> Actor {
        if refuse_profile_write(&self.cx).is_ok() {
            Actor::Person
        } else {
            Actor::Bot
        }
    }

    /// The seat may write at all: no bot and no run (`no-right`, `what` names the thing), and the owner is known
    /// (`no-right{cause=owner-not-known-yet}`). EVERY change goes through here, the administrator's too.
    pub(crate) fn seat_writes(&self, what: &str) -> Result<(), Coded<SettingCode>> {
        refuse_profile_write(&self.cx).map_err(|_| no_right(what))?;
        if self.owner.is_none() {
            return Err(no_right(what).with_text(keys::CAUSE, OWNER_UNKNOWN));
        }
        Ok(())
    }

    /// The person's own settings and profiles: the seat may write AND is the owner's.
    pub(crate) fn owner_writes(&self, what: &str) -> Result<(), Coded<SettingCode>> {
        self.seat_writes(what)?;
        if owns(&self.cx, self.owner.as_ref()) {
            Ok(())
        } else {
            Err(no_right(what))
        }
    }
}
