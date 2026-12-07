//! The generic module core: `apply` is a lookup.
//!
//! Pattern: Front Controller over a Registry of Command handlers; Adapter from [`Parts`] to `ModuleCore`.

use std::rc::Rc;

use fs_interfaces::module::{
    Applied, Blob, ChangeFeed, ChangePage, ChangesQuery, Context, FeedBreak, Follow, Invocation,
    ModuleCore, Page, PageQuery, Refusal, RightsRules, StepRef,
};
use fs_interfaces::object::Command;
use fs_types::Utc;

use super::Parts;

/// The "now" a command counts for.
type Clock = Rc<dyn Fn() -> Utc>;

fn system_clock() -> Utc {
    Utc::from_millis(chrono::Utc::now().timestamp_millis())
}

/// Pattern: Front Controller - the ONE module core for every module that brings its commands as handler objects
/// ([`Parts`]). Wrap it in [`Guarded`](crate::Guarded) like a hand-written core; it is never served without it.
pub struct Handled<P: Parts> {
    parts: P,
    clock: Clock,
}

impl<P: Parts> Handled<P> {
    /// The core over the parts of one module.
    #[must_use]
    pub fn new(parts: P) -> Self {
        Self::with_clock(parts, Rc::new(system_clock))
    }

    /// Like [`new`](Self::new) with an own clock for the stamp (tests; never a value from a caller).
    #[must_use]
    pub fn with_clock(parts: P, clock: Rc<dyn Fn() -> Utc>) -> Self {
        Self { parts, clock }
    }

    /// The parts of the module (for a program that needs its own counters; never a way around the rules).
    #[must_use]
    pub fn parts(&self) -> &P {
        &self.parts
    }
}

impl<P: Parts> ModuleCore for Handled<P> {
    fn level(&self) -> u32 {
        self.parts.level()
    }

    fn provider(&self) -> &str {
        self.parts.provider()
    }

    fn rules(&self) -> &dyn RightsRules {
        self.parts.rules()
    }

    async fn page(&self, cx: &Context, query: PageQuery) -> Result<Page, Refusal> {
        self.parts.page(cx, query).await
    }

    async fn blob(&self, cx: &Context, record: &str, field: &str) -> Result<Blob, Refusal> {
        self.parts.blob(cx, record, field).await
    }

    /// Lookup by key, stamp, one unit of work, the handler. A key without a handler or without a declaration is
    /// `unknown-command` 404; the answer does not say which of the two is missing.
    async fn apply(&self, cx: &Context, command: Invocation) -> Result<Applied, Refusal> {
        let handler = self.parts.handlers().get(&command.command);
        let facts = self.parts.facts(&command.command);
        let (Some(handler), Some(facts)) = (handler, facts) else {
            return Err(Refusal::of("unknown-command", 404, &command.command));
        };
        let mut asked = Command::new(&facts.kind, &facts.activity, &command.command);
        asked.what = command;
        // `cx` is the context `Guarded` built from the connection (it carries the run, if the seat is one); the rules were asked.
        let sent = asked.stamped_by_connection(cx.clone(), (self.clock)());
        let unit = self.parts.unit(cx);
        handler.run(&unit, &sent).await
    }

    async fn revert(&self, cx: &Context, change: &str, step: StepRef) -> Result<Applied, Refusal> {
        self.parts.revert(cx, change, step).await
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
