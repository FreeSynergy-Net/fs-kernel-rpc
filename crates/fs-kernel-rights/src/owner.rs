//! Only the owner of this installation.
//!
//! Pattern: Strategy (`RightsRules`) + Template Method - the own check first, the module's [`OwnerExtra`] only after it
//! allowed. The transport already admits only the OS user of the service, so this is the second lock, not the first.
//! Limit: under `OsUserIsPerson` a bot that runs as the same OS user counts as a person; the rules can only tell a bot
//! when the port says so.
//! Extends: `fs_interfaces::module::RightsRules`

use fs_interfaces::module::{Actor, Ask, Caller, Context, HiddenReason, RightsRules, Verdict};
use fs_types::PersonRef;

use crate::code::{NO_CONNECTION, NOT_A_PERSON, NOT_THE_OWNER, RefusalCode};
use crate::extra::{FieldRef, Nothing, OwnerExtra};

/// Pattern: Strategy (`RightsRules`) + Template Method - only a PERSON, on a living connection, acting for the owner.
/// The owner is the one read at the start of the service; this object never changes it.
#[derive(Clone, Debug)]
pub struct OwnerOnly<E: OwnerExtra = Nothing> {
    owner: PersonRef,
    extra: E,
}

impl OwnerOnly {
    /// Only `owner`, with nothing added.
    #[must_use]
    pub fn new(owner: PersonRef) -> Self {
        Self::extended(owner, Nothing)
    }
}

impl<E: OwnerExtra> OwnerOnly<E> {
    /// Only `owner`, and of the owner only what `extra` does not refuse.
    #[must_use]
    pub fn extended(owner: PersonRef, extra: E) -> Self {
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
        (who.person() != &self.owner).then_some(NOT_THE_OWNER)
    }
}

impl<E: OwnerExtra> RightsRules for OwnerOnly<E> {
    fn may(&self, ask: &Ask<'_>) -> Verdict {
        self.stranger(ask.who)
            .or_else(|| self.extra.refuse(ask))
            .map_or(Verdict::Allow, RefusalCode::verdict)
    }

    fn hidden(&self, who: &Context, record: &str, field: &str) -> Option<HiddenReason> {
        if self.stranger(who).is_some() {
            return Some(HiddenReason::NoRight);
        }
        self.extra.hide(who, &FieldRef::new(record, field))
    }
}
