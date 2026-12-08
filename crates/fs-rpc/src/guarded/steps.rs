//! The steps of a call: context, rules, module. Every method of the `FormSource` server goes through these.
//!
//! Pattern: Template Method as a wrapper - declaration, stamp, profile, rules, what must be seen, then the module; the order
//! is written here once.
//! Deviation: none; a verdict is read only through `is_allowed()`.

#![allow(clippy::field_reassign_with_default)] // the values are `#[non_exhaustive]`: built by Default plus assignment
#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value (the trait of the module returns it as it is)

use fs_interfaces::module::{
    Applied, Ask, Blob, ChangePage, ChangesQuery, Context, Follow, HiddenField, Invocation,
    ModuleCore, Page, PageQuery, Refusal, StepRef, Verdict,
};
use fs_types::Utc;

use super::filter_door::Sieve;
use super::proofs::Beside;
use super::wire::{PAGE_LIMIT, admit_invocation, admit_query};
use super::{READ_COMMAND, REVERT_COMMAND, Seat, WATCH_COMMAND};
use crate::page::check_answer;

/// The most pages `page` reads from the module to find one that is not empty after the read right struck its records. The contract says an
/// empty page has an empty `next`, so a page that is empty after striking is never handed out with a cursor. When the limit is reached the
/// answer is an honest refusal (`read-again` 503), not an empty last page: the set may go on, the caller reads again later.
const MAX_STRUCK_PAGES: usize = 64;
/// The most work ONE `page` call under a `where` does: plain pages read from the module, and cut records the condition was
/// asked about. When either reaches it, the answer is a short (or empty) page WITH a cursor; only an empty `next` is the end.
/// A selective filter over a large set is then slow, not unbounded.
pub const WHERE_MAX_EXAMINED: usize = 512;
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
        self.rules_allow(cx, command, record, at)
    }

    /// The rules of the module for the instant `at`.
    fn rules_allow(
        &self,
        cx: &Context,
        command: &str,
        record: Option<&str>,
        at: Utc,
    ) -> Result<(), Refusal> {
        let verdict = self.core.rules().may(&Ask::new(cx, command, record, at));
        if verdict.is_allowed() {
            return Ok(());
        }
        Err(Refusal::forbidden(match &verdict {
            Verdict::Deny { reason } => reason,
            _ => "denied",
        }))
    }

    pub(super) async fn write_steps(
        &self,
        mut inv: Invocation,
        level_two: bool,
        beside: Beside,
    ) -> Result<Applied, Refusal> {
        if !level_two {
            inv.expect = None;
            inv.step = None;
        }
        let Some(seat) = self.seat.as_deref() else {
            return Err(Refusal::forbidden("no-person"));
        };
        // The borders first: nothing of an over-long call is copied, stamped or handed on.
        admit_invocation(&inv)?;
        let cx = seat.context();
        // The declaration first, before profile and rules: unknown key (its text is cut inside `admit`, the one place),
        // then a command for people only sent by a bot or a run.
        let facts = self.core.declared().admit(&inv.command, &cx)?;
        // ONE now and ONE stamp per command: kind and activity from the declaration, the arguments of the call, the trail
        // of the seat's run. The profile is asked about THIS stamp and the module is handed the same one.
        let at = (self.clock)();
        let stamped = seat.stamp(facts, inv, at);
        if facts.reads.is_some() {
            // A read word never reaches `apply`; the read door that answers it is not built yet.
            return Err(Refusal::of("unsupported", 501, "read-word"));
        }
        // A conflict names fields of THIS record, whatever `by` says.
        let record = stamped.command().what.record.as_deref();
        self.ports.clears_stamp(seat, &stamped).await?;
        self.rules_allow(&cx, &stamped.command().what.command, record, at)?;
        // The LAST step before `apply`: a command that was refused above used no proof up.
        self.show(seat, &stamped, &facts.sees, &beside).await?;
        self.core
            .apply(&stamped)
            .await
            .map_err(|r| self.scrub(&cx, r, record))
    }

    /// Fill `may` and `hidden` from the rules. The module lists the commands it offers; the wrapper only strikes out what is
    /// not declared and what the rules refuse, and a hidden field loses its value (nothing leaks through `values`).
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
        let declared = self.core.declared();
        let offered = |c: &str, record: Option<&str>| {
            declared.get(c).is_some() && rules.may(&Ask::new(cx, c, record, at)).is_allowed()
        };
        page.may.retain(|c| offered(c, None));
        for rec in &mut page.records {
            let id = rec.id.clone();
            rec.may.retain(|c| offered(c, Some(&id)));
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

    /// The ONE door of a read. A `where` is applied HERE, after the cut: the module is asked for the plain page, the read
    /// right and the hidden fields strike it, and only then the condition is asked about each record that is left.
    pub(super) async fn page_steps(&self, mut query: PageQuery) -> Result<Page, Refusal> {
        let cx = self.context()?;
        // The borders of both links, before the form is looked up.
        admit_query(&mut query)?;
        // Before anything is spent and before the module is asked for a record: a `where` this form does not take fails the
        // whole call. `open` TAKES the filter out of the query, so none reaches `ModuleRead::page`.
        let sieve = Sieve::open(&self.core, &mut query)?;
        // Step 2b for a read: ONE step per call; what a pushed `watch` event or a later page costs is not counted here.
        self.seat_clears(READ_COMMAND, (self.clock)()).await?;
        let mut struck = false;
        let (mut pages, mut examined) = (0, 0);
        loop {
            let mut page = self.core.page(&cx, query.clone()).await?;
            pages += 1;
            struck |= self.screen(&cx, &mut page);
            if let Some(sieve) = &sieve {
                examined += page.records.len();
                sieve.sift(&mut page.records, (self.clock)()).await;
            }
            let spent =
                sieve.is_some() && (pages >= WHERE_MAX_EXAMINED || examined >= WHERE_MAX_EXAMINED);
            if page.records.is_empty() && !page.next.is_empty() && !spent {
                // Nothing to show, but the set goes on: read on.
                if sieve.is_none() && pages >= MAX_STRUCK_PAGES {
                    return Err(Refusal::of("read-again", 503, "too-many-struck-pages"));
                }
                query.cursor = std::mem::take(&mut page.next);
                continue;
            }
            if struck || sieve.is_some() {
                // The module counted before the striking: a count would tell how many records are not there. Under a `where`
                // the door NEVER answers a count: it does not read the whole set.
                page.total = None;
                page.estimate = None;
            }
            return Ok(page);
        }
    }

    pub(super) async fn blob_steps(&self, record: &str, field: &str) -> Result<Blob, Refusal> {
        let cx = self.context()?;
        self.permit(&cx, READ_COMMAND, Some(record), (self.clock)())
            .await?;
        if self.core.rules().hidden(&cx, record, field).is_some() {
            return Err(Refusal::forbidden("hidden"));
        }
        self.core.blob(&cx, record, field).await
    }

    pub(super) async fn revert_steps(
        &self,
        change: &str,
        step: StepRef,
    ) -> Result<Applied, Refusal> {
        let cx = self.context()?;
        let at = (self.clock)();
        self.permit(&cx, REVERT_COMMAND, Some(change), at).await?;
        self.core
            .revert(&cx, change, step, at)
            .await
            .map_err(|r| self.scrub(&cx, r, None))
    }

    pub(super) async fn changes_steps(&self, query: ChangesQuery) -> Result<ChangePage, Refusal> {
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
        query.limit = query.limit.min(PAGE_LIMIT);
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
            .map(|c| c.object.len() + c.activity.len() + c.origin.person().len() + 256)
            .sum();
        check_answer(weight).map_err(|_| Refusal::forbidden("too-large"))?;
        Ok(page)
    }

    /// Step 2b for `watch` (one step for the subscription; the events pushed later are not counted), then `unknown-form`
    /// and `unknown-scope` before anything is subscribed: first the fixed id of the scope (a rename must not move the
    /// subscription), then the filter on that id.
    pub(super) async fn follow_steps(
        &self,
        cx: &Context,
        form: &str,
        scope: &str,
    ) -> Result<Follow, Refusal> {
        self.seat_clears(WATCH_COMMAND, (self.clock)()).await?;
        let id = self.core.resolve_scope(cx, form, scope).await?;
        self.core.follows(cx, form, &id)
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
