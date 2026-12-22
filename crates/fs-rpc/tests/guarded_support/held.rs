//! A test keeps its own handle on the module it wraps (`Guarded` gives none out).
//!
//! Pattern: Proxy (`Shared`: the module behind a counted reference) + Adapter (`Held`: the wrapper and the handle together).
#![allow(dead_code)]

use std::ops::{Deref, DerefMut};
use std::rc::Rc;

use fs_kernel_interfaces::module::{
    Applied, Blob, ChangeFeed, ChangePage, ChangesQuery, ClearedRevert, Context, Declaration,
    FeedBreak, Follow, ModuleCore, ModuleRead, Page, PageQuery, PulledBlob, Refusal, RightsRules,
    StepRef,
};
use fs_kernel_interfaces::object::{ConditionMaker, Registry, Stamped};
use fs_kernel_types::Utc;
use fs_rpc::handled::ReadForms;
use fs_rpc::{Guarded, Ports};

/// The module `M`, shared between the wrapper and the test.
pub struct Shared<M>(Rc<M>);

impl<M: ModuleCore> ModuleRead for Shared<M> {
    fn level(&self) -> u32 {
        self.0.level()
    }
    fn provider(&self) -> &str {
        self.0.provider()
    }
    fn rules(&self) -> &dyn RightsRules {
        self.0.rules()
    }
    fn declared(&self) -> &Declaration {
        self.0.declared()
    }
    fn filters(&self, form: &str) -> Option<&Registry<dyn ConditionMaker>> {
        self.0.filters(form)
    }
    async fn page(&self, cx: &Context, query: PageQuery) -> Result<Page, Refusal> {
        self.0.page(cx, query).await
    }
    async fn blob(&self, cx: &Context, record: &str, field: &str) -> Result<Blob, Refusal> {
        self.0.blob(cx, record, field).await
    }
    async fn changes(&self, cx: &Context, query: ChangesQuery) -> Result<ChangePage, Refusal> {
        self.0.changes(cx, query).await
    }
    fn feed(&self, sink: ChangeFeed) {
        self.0.feed(sink);
    }
    fn on_feed_break(&self, sink: FeedBreak) {
        self.0.on_feed_break(sink);
    }
    async fn resolve_scope(
        &self,
        cx: &Context,
        form: &str,
        scope: &str,
    ) -> Result<String, Refusal> {
        self.0.resolve_scope(cx, form, scope).await
    }
    fn follows(&self, cx: &Context, form: &str, scope: &str) -> Result<Follow, Refusal> {
        self.0.follows(cx, form, scope)
    }
}

impl<M: ModuleCore> ModuleCore for Shared<M> {
    async fn apply(&self, sent: &Stamped) -> Result<Applied, Refusal> {
        self.0.apply(sent).await
    }
    async fn apply_with_blob(
        &self,
        sent: &Stamped,
        source: &impl PulledBlob,
    ) -> Result<Applied, Refusal> {
        self.0.apply_with_blob(sent, source).await
    }
    async fn revert(
        &self,
        cleared: ClearedRevert<'_>,
        step: StepRef,
        at: Utc,
    ) -> Result<Applied, Refusal> {
        self.0.revert(cleared, step, at).await
    }
    async fn command_of(&self, cx: &Context, change: &str) -> Result<Option<String>, Refusal> {
        self.0.command_of(cx, change).await
    }
}

/// A wrapper and the test's handle on its module.
pub struct Held<M: ModuleCore> {
    guarded: Guarded<Shared<M>>,
    core: Rc<M>,
}

impl<M: ModuleCore> Held<M> {
    pub fn new(core: M, ports: Ports) -> Self {
        let core = Rc::new(core);
        let guarded = Guarded::new(Shared(core.clone()), ports);
        Self { guarded, core }
    }

    pub fn with_clock(
        core: M,
        ports: Ports,
        clock: std::sync::Arc<dyn fs_kernel_types::Clock>,
    ) -> Self {
        let core = Rc::new(core);
        let guarded = Guarded::with_clock(Shared(core.clone()), ports, clock);
        Self { guarded, core }
    }

    pub fn core(&self) -> &Rc<M> {
        &self.core
    }

    /// [`Guarded::with_blob_limits`], keeping the handle.
    pub fn with_blob_limits(mut self, limits: fs_rpc::BlobLimits) -> Self {
        self.guarded = self.guarded.with_blob_limits(limits);
        self
    }

    /// [`Guarded::provable`], keeping the handle.
    pub fn provable(mut self, kind: &str, forms: &ReadForms) -> Self {
        self.guarded = self.guarded.provable(kind, forms);
        self
    }
}

impl<M: ModuleCore> Deref for Held<M> {
    type Target = Guarded<Shared<M>>;
    fn deref(&self) -> &Self::Target {
        &self.guarded
    }
}

impl<M: ModuleCore> DerefMut for Held<M> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.guarded
    }
}
