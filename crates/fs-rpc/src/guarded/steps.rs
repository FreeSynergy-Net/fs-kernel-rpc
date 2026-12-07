//! The steps of a call: context, rules, module. Every method of the `FormSource` server goes through these.
//!
//! Pattern: Template Method as a wrapper - declaration, rules, stamp, then the module; the order is written here once.
//! Deviation: none; a verdict is read only through `is_allowed()`.

#![allow(clippy::field_reassign_with_default)] // the values are `#[non_exhaustive]`: built by Default plus assignment
#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value (the trait of the module returns it as it is)

use fs_interfaces::module::{
    Applied, Ask, Blob, ChangePage, ChangesQuery, CommandFacts, Context, HiddenField, Invocation,
    ModuleCore, Page, PageQuery, Refusal, StepRef, Verdict,
};
use fs_interfaces::object::{Command, Stamped};

use fs_types::Utc;

use super::{READ_COMMAND, REVERT_COMMAND, Seat, WATCH_COMMAND};
use crate::page::check_answer;

/// The most changes one `changes` call asks the module for.
const CHANGES_LIMIT: u32 = 1000;
/// The most pages `page` reads from the module to find one that is not empty after the read right struck its records. The contract says an
/// empty page has an empty `next`, so a page that is empty after striking is never handed out with a cursor. When the limit is reached the
/// answer is an honest refusal (`read-again` 503), not an empty last page: the set may go on, the caller reads again later.
const MAX_STRUCK_PAGES: usize = 64;
use super::conn::Conn;

impl<M: ModuleCore> Conn<M> {
    pub(super) fn context(&self) -> Result<Context, Refusal> {
        self.seat
            .as_deref()
            .map(Seat::context)
            .ok_or_else(|| Refusal::forbidden("no-person"))
    }

    /// Step (2b) on the seat of this connection ([`Ports::clears`](super::Ports::clears)).
    pub(super) async fn seat_clears(&self, command: &str, at: Utc) -> Result<(), Refusal> {
        let Some(seat) = &self.seat else {
            return Err(Refusal::forbidden("no-person"));
        };
        self.ports.clears(seat, command, at).await
    }

    /// Ask the profile of the seat, then the rules, both for the instant `at`. Only `is_allowed()` lets a call pass: a
    /// verdict this code does not know is a refusal.
    pub(super) async fn permit(
        &self,
        cx: &Context,
        command: &str,
        record: Option<&str>,
        at: Utc,
    ) -> Result<(), Refusal> {
        // Step 2b, directly BEFORE the rules of the module: the profile of the seat can only narrow what the rules allow.
        self.seat_clears(command, at).await?;
        let verdict = self.core.rules().may(&Ask::new(cx, command, record, at));
        if verdict.is_allowed() {
            return Ok(());
        }
        Err(Refusal::forbidden(match &verdict {
            Verdict::Deny { reason } => reason,
            _ => "denied",
        }))
    }

    pub(super) async fn write(
        &self,
        mut inv: Invocation,
        level_two: bool,
    ) -> Result<Applied, Refusal> {
        if !level_two {
            inv.expect = None;
            inv.step = None;
        }
        let cx = self.context()?;
        // The declaration first, before profile and rules: unknown key (its text is cut inside `admit`, the one place),
        // then a command for people only sent by a bot or a run.
        let facts = self.core.declared().admit(&inv.command, &cx)?;
        if facts.reads.is_some() {
            // A read word never reaches `apply`; the read door that answers it is not built yet.
            return Err(Refusal::of("unsupported", 501, "read-word"));
        }
        // ONE now per command: the rules are asked for it and the stamp carries it.
        let at = (self.clock)();
        self.permit(&cx, &inv.command, inv.record.as_deref(), at)
            .await?;
        // Cloned before the stamp takes `inv`: a conflict names fields of THIS record, whatever `by` says.
        let record = inv.record.clone();
        let sent = self.stamp(facts, inv, cx.clone(), at);
        self.core
            .apply(&sent)
            .await
            .map_err(|r| self.scrub(&cx, r, record.as_deref()))
    }

    /// The stamp of a command that was let through: kind and activity from the declaration, the arguments of the call,
    /// the trail of the seat's run (empty without one - never anything a caller sent), the context of the connection.
    fn stamp(&self, facts: &CommandFacts, inv: Invocation, cx: Context, at: Utc) -> Stamped {
        let trail = self
            .seat
            .as_deref()
            .and_then(Seat::run)
            .map(|run| run.trail().clone())
            .unwrap_or_default();
        let mut command = Command::new(&facts.kind, &facts.activity, &inv.command).under(trail);
        command.what = inv;
        command.stamped_by_connection(cx, at)
    }

    /// Fill `may` and `hidden` from the rules. The module lists the commands it offers; the wrapper only strikes out what the
    /// rules refuse, and a hidden field loses its value (nothing leaks through `values`).
    /// Returns whether a record was struck out by the read right.
    pub(super) fn screen(&self, cx: &Context, page: &mut Page) -> bool {
        let rules = self.core.rules();
        let at = (self.clock)();
        // The read right first: a record the rules refuse `form.read` is not in the answer (it is not hidden, it is not there).
        let before = page.records.len();
        page.records.retain(|r| {
            rules
                .may(&Ask::new(cx, READ_COMMAND, Some(&r.id), at))
                .is_allowed()
        });
        page.may
            .retain(|c| rules.may(&Ask::new(cx, c, None, at)).is_allowed());
        for rec in &mut page.records {
            let id = rec.id.clone();
            rec.may
                .retain(|c| rules.may(&Ask::new(cx, c, Some(&id), at)).is_allowed());
            let paths: Vec<String> = rec.values.iter().map(|v| v.path.clone()).collect();
            for path in paths {
                if let Some(reason) = rules.hidden(cx, &id, &path) {
                    rec.values.retain(|v| v.path != path);
                    if !rec.hidden.iter().any(|h| h.path == path) {
                        rec.hidden.push(HiddenField::new(&path, reason));
                    }
                }
            }
        }
        page.records.len() < before
    }

    pub(super) async fn read_page(&self, query: PageQuery) -> Result<Page, Refusal> {
        let cx = self.context()?;
        // The declaration, before anything is spent and before the module is asked: a `where` for a form that declared no
        // filters is `unsupported`, a leaf kind outside the declared list is `bad-arguments`. A module that never reads
        // `PageQuery::filter` is so never reached with one - it cannot answer the unfiltered page by not looking.
        query.admit_filter(self.filters.of(&query.form))?;
        // Step 2b for a read: ONE step per call; what a pushed `watch` event or a later page costs is not counted here.
        self.seat_clears(READ_COMMAND, (self.clock)()).await?;
        let filtered = query.filter.is_some();
        let mut query = query;
        let mut struck = false;
        for _ in 0..MAX_STRUCK_PAGES {
            let mut page = self.core.page(&cx, query.clone()).await?;
            struck |= self.screen(&cx, &mut page);
            if !filtered && page.records.is_empty() && !page.next.is_empty() {
                // Empty after striking, but the set goes on: without a `where` an empty page never carries a `next`
                // (formsource.capnp), read on. Under a `where` ONLY an empty `next` is the end (level 3): a short or empty
                // page with a cursor is the answer, and reading on would undo the module's maximum of examined records.
                query.cursor = std::mem::take(&mut page.next);
                continue;
            }
            if struck || filtered {
                // The module counted before the striking: a count would tell how many records are not there. Under a `where`
                // the door NEVER answers a count: a module's count under a filter runs over records the asker may not see.
                page.total = None;
                page.estimate = None;
            }
            return Ok(page);
        }
        let mut r = Refusal::default();
        r.kind = "read-again".into();
        r.status = 503;
        r.detail = "too-many-struck-pages".into();
        Err(r)
    }

    pub(super) async fn read_blob(&self, record: &str, field: &str) -> Result<Blob, Refusal> {
        let cx = self.context()?;
        self.permit(&cx, READ_COMMAND, Some(record), (self.clock)())
            .await?;
        if self.core.rules().hidden(&cx, record, field).is_some() {
            return Err(Refusal::forbidden("hidden"));
        }
        self.core.blob(&cx, record, field).await
    }

    pub(super) async fn revert(&self, change: &str, step: StepRef) -> Result<Applied, Refusal> {
        let cx = self.context()?;
        let at = (self.clock)();
        self.permit(&cx, REVERT_COMMAND, Some(change), at).await?;
        self.core
            .revert(&cx, change, step, at)
            .await
            .map_err(|r| self.scrub(&cx, r, None))
    }

    pub(super) async fn changes(&self, query: ChangesQuery) -> Result<ChangePage, Refusal> {
        let cx = self.context()?;
        self.seat_clears(READ_COMMAND, (self.clock)()).await?;
        let mut query = query;
        // First the fixed id of the scope (unknown = exception, BEFORE the module is asked for changes), then the filter on that id.
        let id = self
            .core
            .resolve_scope(&cx, &query.form, &query.scope)
            .await?;
        let follow = self.core.follows(&cx, &query.form, &id)?;
        query.scope = id;
        if query.limit > CHANGES_LIMIT {
            query.limit = CHANGES_LIMIT;
        }
        let mut page = self.core.changes(&cx, query).await?;
        // The module filters by the claimed program (not proven); the rules decide what this person may see, as at `watch`.
        let (rules, at) = (self.core.rules(), (self.clock)());
        page.changes.retain(|c| {
            follow.admits(c)
                && rules
                    .may(&Ask::new(&cx, WATCH_COMMAND, Some(&c.object), at))
                    .is_allowed()
        });
        let weight: usize = page
            .changes
            .iter()
            .map(|c| c.object.len() + c.activity.len() + c.origin.person.len() + 256)
            .sum();
        check_answer(weight).map_err(|_| Refusal::forbidden("too-large"))?;
        Ok(page)
    }

    /// A conflict names the current value of a field: a field this person may not see is emptied (a right to change is not a right to see).
    /// Fail closed: `current` is emptied if the module did not name the record of the field (`FieldClash::record` empty), or if the field is
    /// hidden on that record, on `by.object` or on the record of the call (`None` at `revert`, which has no record argument). Every check can
    /// only empty more, never open.
    fn scrub(&self, cx: &Context, mut refusal: Refusal, record: Option<&str>) -> Refusal {
        if let Some(conflict) = &mut refusal.conflict {
            let rules = self.core.rules();
            for clash in &mut conflict.fields {
                let hidden_on = |r: &str| rules.hidden(cx, r, &clash.path).is_some();
                if clash.record.is_empty()
                    || hidden_on(&clash.record)
                    || hidden_on(&conflict.by.object)
                    || record.is_some_and(hidden_on)
                {
                    clash.current.clear();
                }
            }
        }
        refusal
    }
}
