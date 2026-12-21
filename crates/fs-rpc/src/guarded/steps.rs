//! The steps of a call: context, rules, module. Every method of the `FormSource` server goes through these.
//!
//! Pattern: Template Method as a wrapper - declaration, stamp, profile, rules, what must be seen, then the module; the order is written here once.
//! Deviation: none; a ruling is read only in `ruled::grant`.

#![allow(clippy::field_reassign_with_default)] // the values are `#[non_exhaustive]`: built by Default plus assignment
#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value (the trait of the module returns it as it is)

use crate::own_kinds;
use fs_kernel_interfaces::module::kinds;
use fs_kernel_interfaces::module::{
    Applied, Ask, Blob, ChangePage, ChangesQuery, Context, Follow, Invocation, ModuleCore, Page,
    PageQuery, Refusal, StepRef, admit_revert,
};
use fs_types::Utc;

use super::filter_door::Sieve;
use super::hub::hears_of;
use super::proofs::Beside;
use super::ruled::{grant, passes};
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

    /// Ask the profile of the seat, then the rules, both for the instant `at`. Only a yes passes (`ruled::grant`): a no,
    /// a nothing and a not-yet all stop the call.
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
    pub(super) fn rules_allow(
        &self,
        cx: &Context,
        command: &str,
        record: Option<&str>,
        at: Utc,
    ) -> Result<(), Refusal> {
        grant(self.core.rules(), &Ask::new(cx, command, record, at)).map(|_| ())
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
        // An AI seat reads and nothing else; after the audience, so a people-only word still says `human-only`.
        seat.reads_only(facts)?;
        // ONE now and ONE stamp per command: kind and activity from the declaration, the arguments of the call, the trail
        // of the seat's run. The profile is asked about THIS stamp and the module is handed the same one.
        let at = (self.clock)();
        let stamped = seat.stamp(facts, inv, at);
        if let Some(word) = &facts.reads {
            // A read word never reaches `apply`: the read door answers it.
            return self.word_steps(seat, word, &stamped, at).await;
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

    /// The ONE door of a read. A `where` is applied HERE, after the cut: the module is asked for the plain page, the read
    /// right and the hidden fields strike it, and only then the condition is asked about each record that is left.
    pub(super) async fn page_steps(&self, mut query: PageQuery) -> Result<Page, Refusal> {
        let cx = self.context()?;
        // The borders of both links, before the form is looked up.
        admit_query(&mut query)?;
        // Before anything is spent and before the module is asked for a record: a `where` this form does not take fails the
        // whole call. `open` TAKES the filter out of the query, so none reaches `ModuleRead::page`.
        let sieve = Sieve::open(&self.core, &mut query)?;
        // Step 2b for a read: ONE step per call; what a later page costs is not counted here.
        self.seat_clears(READ_COMMAND, (self.clock)()).await?;
        // A `where` that names a field hidden from this asker is refused whole, before the module is asked for a record (a
        // record that is not there and a record that hides the field must not tell apart by what a filter keeps).
        if let Some(sieve) = &sieve {
            self.refuse_hidden_fields(&cx, &sieve.fields())?;
        }
        // Only a call that starts at the beginning can hold the whole set.
        let from_start = query.cursor.is_empty();
        let mut struck = false;
        let (mut pages, mut examined) = (0, 0);
        loop {
            let mut page = self.core.page(&cx, query.clone()).await?;
            pages += 1;
            struck |= self.screen(&cx, &query.form, &mut page);
            if let Some(sieve) = &sieve {
                examined += page.records.len();
                sieve.sift(&mut page.records, (self.clock)()).await;
            }
            let spent =
                sieve.is_some() && (pages >= WHERE_MAX_EXAMINED || examined >= WHERE_MAX_EXAMINED);
            if page.records.is_empty() && !page.next.is_empty() && !spent {
                // Nothing to show, but the set goes on: read on.
                if sieve.is_none() && pages >= MAX_STRUCK_PAGES {
                    return Err(Refusal::saying(&own_kinds::READ_AGAIN, "read-again"));
                }
                query.cursor = std::mem::take(&mut page.next);
                continue;
            }
            // The module counted before the cut. A count leaves only if THIS call read the whole set and nothing of it
            // was struck or filtered: otherwise it would tell how many records are not shown.
            if !(from_start && page.next.is_empty() && !struck && sieve.is_none()) {
                page.total = None;
                page.estimate = None;
            }
            return Ok(page);
        }
    }

    /// A record the rules refuse, a hidden field and a record that is not there answer the SAME refusal, `forbidden`
    /// `not-shown` (one answer, as at the proof door; its kind `not-shown` is not in the table of `FormSource`): the module
    /// AND the rules are asked every time, whatever the other said. `unsupported` 501 only for a module that has no blobs
    /// at all (it says so for the empty name too), so it tells nothing about a record.
    pub(super) async fn blob_steps(&self, record: &str, field: &str) -> Result<Blob, Refusal> {
        let cx = self.context()?;
        let at = (self.clock)();
        self.seat_clears(READ_COMMAND, at).await?;
        let blob = self.core.blob(&cx, record, field).await;
        let rules = self.core.rules();
        let seen =
            passes(rules, &Ask::new(&cx, READ_COMMAND, Some(record), at)) & self.seat_shows(record);
        let open = rules.hidden(&cx, record, field).is_none();
        match blob {
            Ok(blob) if seen & open => Ok(blob),
            Err(no) if no.is(kinds::UNSUPPORTED) && self.has_no_blobs(&cx).await => {
                Err(Refusal::saying(&kinds::UNSUPPORTED, "blob"))
            }
            _ => Err(Refusal::forbidden("not-shown")),
        }
    }

    async fn has_no_blobs(&self, cx: &Context) -> bool {
        let none = self.core.blob(cx, "", "").await;
        none.is_err_and(|no| no.is(kinds::UNSUPPORTED))
    }

    /// Profile and rules for `change.revert` first, then [`admit_revert`] on the module that takes the change back: it
    /// names the command of the change and asks the declaration (unknown = refused; a command for people only is not
    /// taken back by a bot or a run). Then the profile of the seat is asked about THAT command: a run takes back only what
    /// it may do itself, and pays a second step for it. The name of that command stays in the door: nothing here puts it
    /// into an answer.
    pub(super) async fn revert_steps(
        &self,
        change: &str,
        step: StepRef,
    ) -> Result<Applied, Refusal> {
        let cx = self.context()?;
        let at = (self.clock)();
        self.permit(&cx, REVERT_COMMAND, Some(change), at).await?;
        // A failed lookup is a refusal of the module like any other: screened too.
        let cleared = admit_revert(self.core.as_ref(), &cx, change)
            .await
            .map_err(|r| self.scrub(&cx, r, None))?;
        self.clears_undone(cleared.command(), at).await?;
        self.core
            .revert(cleared, step, at)
            .await
            .map_err(|r| self.scrub(&cx, r, None))
    }

    /// Step 2b for the command a `revert` undoes: the key alone, no record and no arguments (so a `sees` parameter of
    /// that command asks for no proof here). A person without a run passes; a run is charged one step.
    async fn clears_undone(&self, command: &str, at: Utc) -> Result<(), Refusal> {
        let Some(seat) = self.seat.as_deref() else {
            return Err(Refusal::forbidden("no-person"));
        };
        let facts = self.core.declared().admit(command, &seat.context())?;
        let mut what = Invocation::default();
        command.clone_into(&mut what.command);
        let stamped = seat.stamp(facts, what, at);
        self.ports.clears_stamp(seat, &stamped).await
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
            follow.admits(c) && self.seat_shows(&c.object) && hears_of(rules, &cx, &c.object, at)
        });
        let weight: usize = page
            .changes
            .iter()
            .map(|c| c.object.len() + c.activity.len() + c.origin.person().len() + 256)
            .sum();
        check_answer(weight).map_err(|_| Refusal::forbidden("too-large"))?;
        Ok(page)
    }

    /// Step 2b for `watch` (a run is refused here, so no push is ever owed to a budget), then `unknown-form`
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
}
