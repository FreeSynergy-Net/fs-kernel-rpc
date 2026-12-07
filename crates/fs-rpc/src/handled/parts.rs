//! What a module supplies to the generic core, once.
//!
//! Pattern: Strategy (the parts of one module behind one interface).

use fs_interfaces::module::{Applied, Context, ModuleRead, Refusal, StepRef};
use fs_interfaces::object::Handlers;
use fs_types::Utc;

/// Pattern: Strategy - the parts of ONE module: its reading half ([`ModuleRead`], with its rules and its declaration),
/// its commands as handler objects, its unit of work and its way back. Everything else of a module core is written once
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

    /// Take a change back (the whole unit); `at` is the instant the rules were asked for (`ModuleCore::revert`).
    ///
    /// The wrapper cannot know which command a change was, so the module asks
    /// `self.declared().admit(<key of that command>, cx)` itself: a command for people only is not taken back by a bot
    /// or a run.
    ///
    /// # Errors
    /// [`Refusal`]: `conflict`, `not-revertible`, `gone`, `forbidden` (`human-only`).
    async fn revert(
        &self,
        cx: &Context,
        change: &str,
        step: StepRef,
        at: Utc,
    ) -> Result<Applied, Refusal>;
}
