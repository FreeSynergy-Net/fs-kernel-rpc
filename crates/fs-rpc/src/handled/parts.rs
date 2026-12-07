//! What a module supplies to the generic core, once.
//!
//! Pattern: Strategy (the parts of one module behind one interface).

use fs_interfaces::module::{
    Applied, Blob, ChangeFeed, ChangePage, ChangesQuery, Context, FeedBreak, Follow, Page,
    PageQuery, Refusal, RightsRules, StepRef,
};
use fs_interfaces::object::Handlers;

use super::CommandFacts;

/// Pattern: Strategy - the parts of ONE module: its commands as handler objects, its unit of work, its page reader and its
/// rules. Everything else of a module core is written once in [`Handled`](super::Handled).
///
/// A module never checks rights here ([`rules`](Parts::rules) are asked by `Guarded` before) and keeps no "current user":
/// `cx` is always the context of the connection.
#[allow(async_fn_in_trait)]
pub trait Parts: 'static {
    /// The unit of work a handler runs on: the module's store asked as the person of ONE request. One command = one unit =
    /// one transaction and one undo unit, however many objects of the module it touches.
    type Unit;

    /// The own `FormSource` level of the module.
    fn level(&self) -> u32;

    /// The id of the module as provider (`AppStream` id).
    fn provider(&self) -> &str;

    /// The rules of this module.
    fn rules(&self) -> &dyn RightsRules;

    /// The commands of the module, by contract key: the ONE place of registration. A key that is not here does not exist.
    fn handlers(&self) -> &Handlers<Self::Unit>;

    /// What the declaration says about the command `key`; `None` = not declared. A handler without a declaration is not
    /// served (`unknown-command`): the declaration and the handlers must name the same keys.
    fn facts(&self, key: &str) -> Option<CommandFacts>;

    /// The unit of work for the request of `cx`. Called once per command, directly before the handler.
    fn unit(&self, cx: &Context) -> Self::Unit;

    /// One page of records of a form: the module's ONE page reader. Windows, the read words ([`ReadWord`](super::ReadWord))
    /// and the default tree all read through it, behind the screen of `Guarded`.
    ///
    /// # Errors
    /// [`Refusal`]: unknown form or scope, bad cursor, `bad-arguments` (the condition), `unsupported` (cannot filter).
    async fn page(&self, cx: &Context, query: PageQuery) -> Result<Page, Refusal>;

    /// The bytes of a binary field.
    ///
    /// # Errors
    /// [`Refusal`]: unsupported, or no such record or field.
    async fn blob(&self, cx: &Context, record: &str, field: &str) -> Result<Blob, Refusal>;

    /// Take a change back (the whole unit).
    ///
    /// # Errors
    /// [`Refusal`]: `conflict`, `not-revertible`, `gone`.
    async fn revert(&self, cx: &Context, change: &str, step: StepRef) -> Result<Applied, Refusal>;

    /// The changes of the asking program, or of one run.
    ///
    /// # Errors
    /// [`Refusal`]: bad cursor.
    async fn changes(&self, cx: &Context, query: ChangesQuery) -> Result<ChangePage, Refusal>;

    /// Register `sink` for every change of this module (as `ModuleCore::feed`).
    fn feed(&self, sink: ChangeFeed);

    /// Register where the module reports that its feed lost changes or ended (as `ModuleCore::on_feed_break`).
    fn on_feed_break(&self, _sink: FeedBreak) {}

    /// The fixed id of a scope (as `ModuleCore::resolve_scope`); the default passes it through.
    ///
    /// # Errors
    /// [`Refusal`]: unknown scope (`unknown-scope`, 404).
    async fn resolve_scope(
        &self,
        _cx: &Context,
        _form: &str,
        scope: &str,
    ) -> Result<String, Refusal> {
        Ok(scope.to_owned())
    }

    /// Which changes of `form` and `scope` a subscriber sees (as `ModuleCore::follows`); the default follows everything.
    ///
    /// # Errors
    /// [`Refusal`]: unknown form or scope.
    #[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
    fn follows(&self, _cx: &Context, _form: &str, _scope: &str) -> Result<Follow, Refusal> {
        Ok(Follow::all())
    }
}
