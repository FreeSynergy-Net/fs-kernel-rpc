//! The generic module core: `apply` is a lookup.
//!
//! Pattern: Front Controller over a Registry of Command handlers; Adapter from [`Parts`] to `ModuleCore`.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::kinds;
use fs_kernel_interfaces::module::{
    Applied, Blob, ChangeFeed, ChangePage, ChangesQuery, ClearedRevert, Context, Declaration,
    FeedBreak, Follow, ModuleCore, ModuleRead, Page, PageQuery, PulledBlob, Refusal, RightsRules,
    StepRef,
};
use fs_kernel_interfaces::object::{ConditionMaker, Registry, Stamped};
use fs_kernel_types::Utc;

use super::Parts;

/// Pattern: Front Controller - the ONE module core for every module that brings its commands as handler objects
/// ([`Parts`]). It stamps nothing and has no clock: it gets the [`Stamped`] the wrapper made and looks the handler up.
pub struct Handled<P: Parts> {
    parts: P,
}

impl<P: Parts> Handled<P> {
    /// The core over the parts of one module. "Declared = handled" is asked HERE, once, because here both sets are
    /// visible ([`Declaration::handled_by`]).
    ///
    /// # Errors
    /// `bad-arguments`: a declared command without a handler, or a handler without a declaration (or for a read word,
    /// which the wrapper answers itself). The module does not start.
    pub fn new(parts: P) -> Result<Self, Refusal> {
        parts.declared().handled_by(parts.handlers().keys())?;
        Ok(Self { parts })
    }
}

impl<P: Parts> ModuleRead for Handled<P> {
    fn level(&self) -> u32 {
        self.parts.level()
    }

    fn provider(&self) -> &str {
        self.parts.provider()
    }

    fn rules(&self) -> &dyn RightsRules {
        self.parts.rules()
    }

    fn declared(&self) -> &Declaration {
        self.parts.declared()
    }

    fn filters(&self, form: &str) -> Option<&Registry<dyn ConditionMaker>> {
        self.parts.filters(form)
    }

    /// The decorator passes the typed ask on: the entry that answers (type and form) has its own leaves.
    fn filters_for(&self, query: &PageQuery) -> Option<&Registry<dyn ConditionMaker>> {
        self.parts.filters_for(query)
    }

    async fn page(&self, cx: &Context, query: PageQuery) -> Result<Page, Refusal> {
        self.parts.page(cx, query).await
    }

    async fn blob(&self, cx: &Context, record: &str, field: &str) -> Result<Blob, Refusal> {
        self.parts.blob(cx, record, field).await
    }

    async fn changes(&self, cx: &Context, query: ChangesQuery) -> Result<ChangePage, Refusal> {
        self.parts.changes(cx, query).await
    }

    fn feed(&self, sink: ChangeFeed) {
        self.parts.feed(sink);
    }

    fn on_feed_break(&self, sink: FeedBreak) {
        self.parts.on_feed_break(sink);
    }

    async fn resolve_scope(
        &self,
        cx: &Context,
        form: &str,
        scope: &str,
    ) -> Result<String, Refusal> {
        self.parts.resolve_scope(cx, form, scope).await
    }

    fn follows(&self, cx: &Context, form: &str, scope: &str) -> Result<Follow, Refusal> {
        self.parts.follows(cx, form, scope)
    }
}

impl<P: Parts> ModuleCore for Handled<P> {
    /// Handler by the key of the stamp, one unit of work for its sender, the handler. The wrapper asked declaration,
    /// human-only, profile and rules before. A key without a handler cannot come through the wrapper ([`Handled::new`]);
    /// if it comes anyway it is `unknown-command` 404, no unit is made, and the key text is not repeated.
    async fn apply(&self, sent: &Stamped) -> Result<Applied, Refusal> {
        let Some(handler) = self.parts.handlers().get(&sent.command().what.command) else {
            return Err(Refusal::saying(&kinds::UNKNOWN_COMMAND, "no handler"));
        };
        let unit = self.parts.unit(sent.who());
        handler.run(&unit, sent).await
    }

    /// The bytes go to the parts as they are: the door has stamped and limited them already.
    async fn apply_with_blob(
        &self,
        sent: &Stamped,
        source: &impl PulledBlob,
    ) -> Result<Applied, Refusal> {
        self.parts.apply_with_blob(sent, source).await
    }

    async fn revert(
        &self,
        cleared: ClearedRevert<'_>,
        step: StepRef,
        at: Utc,
    ) -> Result<Applied, Refusal> {
        self.parts.revert(cleared, step, at).await
    }

    async fn command_of(&self, cx: &Context, change: &str) -> Result<Option<String>, Refusal> {
        self.parts.command_of(cx, change).await
    }
}
