//! The values of the module contract on the wire (`formsource.capnp`).
//!
//! Pattern: Adapter - Rust values <-> Cap'n Proto, one translation for all modules (no copies). Deviation from the plan: it lives
//! here and not in `fs_interfaces::module::wire` (that file is not landed; card: move it there with the stage 3 landing).
//! An unknown variant of a `#[non_exhaustive]` enum is written as the safest known one, never as "allowed".

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use capnp::Result;
use fs_interfaces::common_capnp::cursor;
use fs_interfaces::formsource_capnp::{
    HiddenReason as WireReason, change_ref, conflict, hidden_field, origin, record_page,
    record_view, write_result,
};
use fs_interfaces::module::{
    Applied, ChangeRef, Conflict, HiddenReason, Invocation, Origin, Page, PageQuery, RecordView,
    Refusal, RevisionToken,
};
use fs_interfaces::object::{SPEC_ARGS_MAX, SPEC_DEPTH_MAX, SPEC_NODES_MAX, SPEC_TEXT_MAX};
use fs_types::CheckedName;
use uuid::Uuid;

use crate::ids::write_uuid;
use crate::problem::{Problem, invalid_request};

/// Pattern: Value Object - one row of the bounds table: the most of one thing a caller may send, and the code that says
/// it was more. A call beyond a bound is refused whole (`bad-arguments` 400), never cut.
#[derive(Clone, Copy)]
pub(super) struct Bound {
    pub(super) max: usize,
    over: &'static str,
}

impl Bound {
    const fn new(max: usize, over: &'static str) -> Self {
        Self { max, over }
    }

    /// # Errors
    /// `bad-arguments` 400: `len` is above the bound.
    pub(super) fn admit(self, len: usize) -> std::result::Result<(), Refusal> {
        if len > self.max {
            return Err(bad_arguments(self.over));
        }
        Ok(())
    }
}

// THE bounds table of the door. Texts are bytes. The socket measures them on the reader before it copies one
// (`wire_read.rs`, `where_wire.rs`); a linked link meets the same rows in the door.
/// Form, scope, record, field, revision, run, step, argument name, audience.
pub(super) const NAME: Bound = Bound::new(256, "a name is too long");
/// A cursor, given back by the caller.
pub(super) const CURSOR: Bound = Bound::new(4096, "a cursor is too long");
/// The number of arguments of a command.
pub(super) const ARGUMENTS: Bound = Bound::new(256, "too many arguments");
// The four borders of a `where` are the contract's: one set for the wire, the flat form and the makers.
pub(super) const WHERE_DEPTH: Bound = Bound::new(SPEC_DEPTH_MAX, "where: too deep");
pub(super) const WHERE_NODES: Bound = Bound::new(SPEC_NODES_MAX, "where: too large");
pub(super) const WHERE_ARGS: Bound = Bound::new(SPEC_ARGS_MAX, "where: too many arguments");
pub(super) const WHERE_TEXT: Bound = Bound::new(SPEC_TEXT_MAX, "where: a text is too long");
/// The most records or changes one call asks a module for. A limit is "at most": a larger one is lowered, not refused.
pub(super) const PAGE_LIMIT: u32 = 1000;

/// The texts and the argument count of a command, from whichever link. The command key is not here: the declaration
/// refuses an unknown one and cuts its text.
///
/// # Errors
/// `bad-arguments` 400: beyond the table.
pub(super) fn admit_invocation(inv: &Invocation) -> std::result::Result<(), Refusal> {
    ARGUMENTS.admit(inv.args.len())?;
    let step = inv.step.as_ref();
    let names = [
        inv.record.as_deref(),
        inv.expect.as_deref(),
        step.map(|s| s.run.as_str()),
        step.map(|s| s.step.as_str()),
    ];
    names
        .into_iter()
        .flatten()
        .chain(inv.args.iter().map(|v| v.path.as_str()))
        .try_for_each(|name| NAME.admit(name.len()))
}

/// The texts of a page query from whichever link, and its limit lowered to [`PAGE_LIMIT`]. The `where` has its own
/// rows, asked where it is opened.
///
/// # Errors
/// `bad-arguments` 400: beyond the table.
pub(super) fn admit_query(query: &mut PageQuery) -> std::result::Result<(), Refusal> {
    NAME.admit(query.form.len())?;
    NAME.admit(query.scope.len())?;
    CURSOR.admit(query.cursor.len())?;
    query.limit = query.limit.min(PAGE_LIMIT);
    Ok(())
}

/// The title of a kind of refusal: a short text for people (RFC 9457 `title`), never the kind itself.
fn title_of(kind: &str) -> String {
    match kind {
        "unknown-form" => "Unknown form",
        "unknown-scope" => "Unknown scope",
        "feed-closed" => "Feed closed",
        "read-again" => "Read again later",
        "bad-arguments" => "Bad arguments",
        "unsupported" => "Not supported",
        "unknown-record" => "Unknown record",
        "unknown-command" => "Unknown command",
        "unknown-change" => "Unknown change",
        "forbidden" => "Not allowed",
        "rejected" => "Rejected",
        "conflict" => "Conflict",
        "internal" => "Internal error",
        other => return format!("Refused ({other})"),
    }
    .to_owned()
}

/// The refusal `bad-arguments` 400: a request the door does not read (beyond the bounds, a cursor that is not text).
pub(super) fn bad_arguments(detail: &str) -> Refusal {
    let mut r = Refusal::default();
    r.kind = "bad-arguments".into();
    r.status = 400;
    r.detail = detail.into();
    r
}

/// The problem of a refusal: type `form-source-<kind>`, a text for people as title, the code as detail.
pub(super) fn problem_of(refusal: &Refusal) -> Problem {
    Problem::new(
        format!("form-source-{}", refusal.kind),
        title_of(&refusal.kind),
        refusal.detail.clone(),
        refusal.status,
    )
}

/// A refusal as an RPC exception (reads have no partial answer).
pub(super) fn refusal_error(refusal: &Refusal) -> capnp::Error {
    problem_of(refusal).into_error()
}

pub(super) fn write_cursor(mut out: cursor::Builder<'_>, next: &str) {
    out.set_opaque(next.as_bytes());
}

fn write_origin(mut out: origin::Builder<'_>, o: &Origin) {
    out.set_person(o.person());
    out.set_program(o.program());
    out.set_instance(o.instance());
    out.set_device(o.device());
}

fn parse_uuid(text: &str) -> Result<Uuid> {
    Uuid::parse_str(text).map_err(|_| invalid_request("a change has no valid id"))
}

/// # Errors
/// The activity (or the change it takes back) is not a UUID.
pub(super) fn write_change_ref(mut out: change_ref::Builder<'_>, c: &ChangeRef) -> Result<()> {
    write_uuid(
        out.reborrow().init_activity(),
        Some(parse_uuid(&c.activity)?),
    );
    out.set_object(c.object.as_str());
    out.set_revision(c.revision.as_str());
    out.set_before(c.before.as_str());
    write_origin(out.reborrow().init_origin(), &c.origin);
    out.set_kind(c.kind.as_str());
    out.reborrow().init_at().set_unix_millis(c.at.millis());
    let undoes = c.undoes.as_deref().map(parse_uuid).transpose()?;
    write_uuid(out.init_undoes(), undoes);
    Ok(())
}

pub(super) fn write_conflict(mut out: conflict::Builder<'_>, c: &Conflict) -> Result<()> {
    write_change_ref(out.reborrow().init_by(), &c.by)?;
    let mut list = out.init_fields(u32::try_from(c.fields.len()).unwrap_or(0));
    for (i, f) in (0..).zip(&c.fields) {
        let mut e = list.reborrow().get(i);
        e.set_path(f.path.as_str());
        e.set_current(f.current.as_str());
        e.set_mine(f.mine.as_str());
    }
    Ok(())
}

pub(super) fn write_applied(mut out: write_result::Builder<'_>, a: &Applied) -> Result<()> {
    out.set_record(a.record.as_str());
    out.set_text(a.text.as_str());
    if let Some(change) = &a.change {
        write_change_ref(out.init_change(), change)?;
    }
    Ok(())
}

fn write_reason(r: HiddenReason) -> WireReason {
    match r {
        HiddenReason::Sensitive => WireReason::Sensitive,
        // `NoRight` and every reason this code does not know: the safe wording.
        _ => WireReason::NoRight,
    }
}

pub(super) fn write_hidden(mut out: hidden_field::Builder<'_>, path: &str, reason: HiddenReason) {
    out.set_path(path);
    out.set_reason(write_reason(reason));
}

fn write_record(mut out: record_view::Builder<'_>, r: &RecordView) {
    out.set_id(r.id.as_str());
    // The token of the version shown; empty text = none (an absent field on an old peer reads the same, so it fails closed).
    out.set_revision(r.revision.as_ref().map_or("", RevisionToken::wire));
    let mut may = out
        .reborrow()
        .init_may(u32::try_from(r.may.len()).unwrap_or(0));
    for (i, c) in (0..).zip(&r.may) {
        may.set(i, c.as_str());
    }
    let mut hidden = out
        .reborrow()
        .init_hidden(u32::try_from(r.hidden.len()).unwrap_or(0));
    for (i, h) in (0..).zip(&r.hidden) {
        write_hidden(hidden.reborrow().get(i), &h.path, h.reason);
    }
    let mut values = out.init_values(u32::try_from(r.values.len()).unwrap_or(0));
    for (i, v) in (0..).zip(&r.values) {
        let mut e = values.reborrow().get(i);
        e.set_path(v.path.as_str());
        e.set_text(v.text.as_str());
    }
}

pub(super) fn write_page(mut out: record_page::Builder<'_>, p: &Page) {
    let mut records = out
        .reborrow()
        .init_records(u32::try_from(p.records.len()).unwrap_or(0));
    for (i, r) in (0..).zip(&p.records) {
        write_record(records.reborrow().get(i), r);
    }
    if let Some(total) = p.total {
        out.set_total(total);
        out.set_has_total(true);
    }
    if let Some(estimate) = p.estimate {
        out.set_total_estimated(estimate);
        out.set_has_estimate(true);
    }
    // Why the page is empty although nothing failed: the kind word and the NAME of a shared text, never a sentence.
    if let Some(notice) = &p.notice {
        let mut wire = out.reborrow().init_notice();
        wire.set_kind(notice.kind().as_str());
        wire.set_text(notice.text().as_str());
    }
    let mut may = out.init_may(u32::try_from(p.may.len()).unwrap_or(0));
    for (i, c) in (0..).zip(&p.may) {
        may.set(i, c.as_str());
    }
}

/// A rough weight of a page in bytes (texts only), for the answer limit.
pub(super) fn weight(p: &Page) -> usize {
    p.records
        .iter()
        .map(|r| {
            r.id.len()
                + r.may.iter().map(String::len).sum::<usize>()
                + r.values
                    .iter()
                    .map(|v| v.path.len() + v.text.len())
                    .sum::<usize>()
        })
        .sum()
}
