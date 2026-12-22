//! Where the rules read the owner from.
//!
//! Pattern: Strategy - a value read once, or shared state that is read again on every question; the rules do not know which.
//! Extends: `fs_kernel_rights::OwnerOnly`

use fs_kernel_types::PersonRef;

/// Pattern: Strategy - the owner of this installation as of NOW. [`OwnerOnly`](crate::OwnerOnly) asks on EVERY question, so a
/// source whose owner changes (the module `person` settling its anchor) refuses from then on whoever acts for the former one.
/// It is told nothing about the asker, so it cannot answer with the asker.
///
/// Not `fs_kernel_interfaces::owner::LocalOwner`: that one may fail and block, and is read once before the store opens.
pub trait InstallationOwner: Send + Sync {
    /// The owner.
    fn person(&self) -> PersonRef;
}

/// The owner a service read at its start: it never changes.
impl InstallationOwner for PersonRef {
    fn person(&self) -> PersonRef {
        self.clone()
    }
}
