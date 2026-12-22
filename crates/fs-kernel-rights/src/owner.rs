//! Only the owner of this installation.
//!
//! Pattern: Strategy (`RightsRules`) + Template Method - the own check first, the module's [`OwnerExtra`] only after it
//! allowed. The transport already admits only the OS user of the service, so this is the second lock, not the first.
//! Limit: under `OsUserIsPerson` a bot that runs as the same OS user counts as a person; the rules can only tell a bot
//! when the port says so.
//! Extends: `fs_kernel_interfaces::module::RightsRules`

use fs_kernel_interfaces::decision::{Decide, Ruling};
use fs_kernel_interfaces::module::{
    Actor, Allowed, Ask, Caller, Context, Denied, HiddenReason, RightsRules, Verdict,
};
use fs_kernel_types::PersonRef;

use crate::code::{NO_CONNECTION, NOT_A_PERSON, NOT_THE_OWNER, RefusalCode};
use crate::extra::{FieldRef, Nothing, OwnerExtra};
use crate::source::InstallationOwner;

/// Pattern: Strategy (`RightsRules`) + Template Method - only a PERSON, on a living connection, acting for the owner.
/// Who the owner is, is asked of the [`InstallationOwner`] on every question; this object never changes it. A module whose
/// owner can change while it serves MUST hand in the shared source, never a [`PersonRef`] copied at the start: the copy
/// would go on allowing the former owner.
#[derive(Clone, Debug)]
pub struct OwnerOnly<E: OwnerExtra = Nothing, O: InstallationOwner = PersonRef> {
    owner: O,
    extra: E,
}

impl<O: InstallationOwner> OwnerOnly<Nothing, O> {
    /// Only `owner`, with nothing added.
    #[must_use]
    pub fn new(owner: O) -> Self {
        Self::extended(owner, Nothing)
    }
}

impl<E: OwnerExtra, O: InstallationOwner> OwnerOnly<E, O> {
    /// Only `owner`, and of the owner only what `extra` does not refuse.
    #[must_use]
    pub fn extended(owner: O, extra: E) -> Self {
        Self { owner, extra }
    }

    /// Why `who` is not the owner in person, or `None`. `!=`, never `== Bot`: an actor added later is refused too.
    fn stranger(&self, who: &Context) -> Option<RefusalCode> {
        if who.actor() != Actor::Person {
            return Some(NOT_A_PERSON);
        }
        // A context never tied to a connection, or whose connection ended, has none.
        if !(matches!(who.caller(), Caller::Connection { .. }) && who.link().living()) {
            return Some(NO_CONNECTION);
        }
        (who.person() != &self.owner.person()).then_some(NOT_THE_OWNER)
    }
}

impl<'a, E: OwnerExtra, O: InstallationOwner> Decide<Ask<'a>> for OwnerOnly<E, O> {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, ask: &Ask<'a>) -> Verdict {
        self.stranger(ask.who)
            .or_else(|| self.extra.refuse(ask))
            .map_or(Ruling::Yes(Allowed::new()), RefusalCode::verdict)
    }
}

impl<E: OwnerExtra, O: InstallationOwner> RightsRules for OwnerOnly<E, O> {
    fn hidden(&self, who: &Context, record: &str, field: &str) -> Option<HiddenReason> {
        if self.stranger(who).is_some() {
            return Some(HiddenReason::NoRight);
        }
        self.extra.hide(who, &FieldRef::new(record, field))
    }
}
