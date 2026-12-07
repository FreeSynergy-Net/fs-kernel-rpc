//! The generic module core: `apply` is a lookup.
//!
//! Pattern: Front Controller over a Registry of Command handlers; Adapter from [`Parts`] to `ModuleCore`.

use std::rc::Rc;

use super::Parts;
use crate::guarded::{Clock, Seats};
use fs_interfaces::module::{
    Applied, Blob, ChangeFeed, ChangePage, ChangesQuery, Context, FeedBreak, Follow, Invocation,
    ModuleCore, Page, PageQuery, Refusal, RightsRules, StepRef,
};
use fs_interfaces::object::Command;

/// Pattern: Front Controller - the ONE module core for every module that brings its commands as handler objects
/// ([`Parts`]). It cannot be made outside this crate: [`Guarded::handled`](crate::Guarded::handled) is its one constructor,
/// so it is never served, and never reachable, without the wrapper.
pub struct Handled<P: Parts> {
    parts: P,
    seats: Rc<Seats>,
    clock: Clock,
}

impl<P: Parts> Handled<P> {
    /// The core over the parts of one module, with the seat ledger and the clock of its wrapper.
    pub(crate) fn seated(parts: P, seats: Rc<Seats>, clock: Clock) -> Self {
        Self {
            parts,
            seats,
            clock,
        }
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

    /// Seat, lookup by key, stamp, one unit of work, the handler.
    ///
    /// The seat first: `cx` must be the context of a connection the ports of this core's wrapper seated, and that
    /// connection must still live - else `forbidden` (`no-seat`) and nothing is stamped. A context built by hand (the
    /// constructors of `Context` and `Connection` are public) therefore gets no stamp, also not through
    /// `Guarded::core()`. A key without a handler or without a declaration is `unknown-command` 404; the answer does not
    /// say which of the two is missing.
    ///
    /// The time of the stamp is read from the clock of the wrapper - the same source the rules were asked with, read a
    /// second time, so it is the same moment or later, never earlier. A rule that depends on the time was asked for the
    /// earlier value; ONE value per command comes when the contract hands it down together with the trail (OM-4c).
    /// Until then the trail of the stamp is empty, and no handler decides anything on it.
    async fn apply(&self, cx: &Context, command: Invocation) -> Result<Applied, Refusal> {
        if !self.seats.made(cx.link()) {
            return Err(Refusal::forbidden("no-seat"));
        }
        let handler = self.parts.handlers().get(&command.command);
        let facts = self.parts.facts(&command.command);
        let (Some(handler), Some(facts)) = (handler, facts) else {
            return Err(Refusal::of("unknown-command", 404, &command.command));
        };
        let mut asked = Command::new(&facts.kind, &facts.activity, &command.command);
        asked.what = command;
        // `cx` comes from a living seat (checked above); it carries the run, if the seat is one. The rules were asked.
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
