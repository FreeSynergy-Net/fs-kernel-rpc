//! The trait of a write word.
//!
//! Pattern: Strategy (see [`RecordWord`]).

use fs_kernel_interfaces::module::Applied;
use fs_kernel_interfaces::object::{Keyed, Reply, Stamped};

use crate::{RecordUnit, ResolvedKind};

/// Pattern: Strategy - one object per write word of the function sets, found by its word ([`Keyed::key`] = `create`, `update` ...),
/// written once for every kind. It never checks rights (the door asked before) and never reads a sender from the arguments.
/// The unit is a type parameter of the TRAIT, so `Arc<dyn RecordWord<HostUnit>>` is object-safe; the answer is the local
/// [`Reply`] (no `Send`), like a `Handler`.
pub trait RecordWord<U: RecordUnit + ?Sized>: Keyed {
    /// Run the word for `kind` on `unit`: ONE read, ONE write, one undo unit.
    fn run<'a>(
        &'a self,
        kind: &'a ResolvedKind,
        unit: &'a U,
        sent: &'a Stamped,
    ) -> Reply<'a, Applied>;
}
