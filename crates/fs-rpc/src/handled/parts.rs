//! What a module supplies to the generic core, once.
//!
//! Pattern: Strategy (the parts of one module behind one interface).

use fs_kernel_interfaces::module::{
    Applied, ClearedRevert, Context, ModuleRead, PulledBlob, Refusal, StepRef, kinds,
};
use fs_kernel_interfaces::object::Handlers;
use fs_kernel_interfaces::object::Stamped;
use fs_kernel_types::Utc;

/// Pattern: Strategy - the parts of ONE module: its reading half ([`ModuleRead`], with its rules and its declaration),
/// its commands as handler objects, its unit of work and its way back (with the name of the command of a change). Everything else of a module core is written once
/// in [`Handled`](super::Handled).
///
/// A module never checks rights here (the wrapper asked the rules before) and keeps no "current user": `cx` is always
/// the context of the connection.
#[allow(async_fn_in_trait)]
pub trait Parts: ModuleRead {
    /// The unit of work a handler runs on: the module's store asked as the person of ONE request. One command = one unit =
    /// one transaction and one undo unit, however many objects of the module it touches.
    type Unit;

    /// The commands of the module, by contract key: the ONE place of registration. They are the declared commands that
    /// are no read word, or the core is not built.
    fn handlers(&self) -> &Handlers<Self::Unit>;

    /// The unit of work for the request of `cx`. Called once per command, directly before the handler.
    fn unit(&self, cx: &Context) -> Self::Unit;

    /// A command that comes WITH bytes (`ModuleCore::apply_with_blob`): the module pulls them from `source`, which the door
    /// already held to its ceiling and its time. The wrapper asked every step of a write before (declaration, audience, profile,
    /// rules), so nothing is asked here. The default refuses `unsupported`: a module that takes no bytes needs no code.
    ///
    /// # Errors
    /// [`Refusal`]: `unsupported` unless the module takes bytes; else as a command.
    async fn apply_with_blob(
        &self,
        sent: &Stamped,
        source: &impl PulledBlob,
    ) -> Result<Applied, Refusal> {
        let _ = (sent, source);
        Err(Refusal::saying(&kinds::UNSUPPORTED, ""))
    }

    /// Take a change back (the whole unit); which change and for whom stand in `cleared`, `at` is the instant the rules
    /// were asked for (`ModuleCore::revert`). The wrapper asked the declaration about the command of the change before
    /// (`admit_revert`), so the module asks nothing about the sender here.
    ///
    /// # Errors
    /// [`Refusal`]: `unknown-change`, `conflict`, `not-revertible`, `gone`.
    async fn revert(
        &self,
        cleared: ClearedRevert<'_>,
        step: StepRef,
        at: Utc,
    ) -> Result<Applied, Refusal>;

    /// The key of the command that made `change`, the original one for an undo; `Ok(None)` for everything `cx` may not
    /// be told about. REQUIRED, with the rules of `ModuleCore::command_of`: the wrapper refuses the revert of a change
    /// without a name.
    ///
    /// # Errors
    /// [`Refusal`]: only when the lookup itself fails.
    async fn command_of(&self, cx: &Context, change: &str) -> Result<Option<String>, Refusal>;
}
