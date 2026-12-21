//! The steps every word shares: what is refused first, how a record is read, what an answer says.
//!
//! Pattern: Template Method (as functions) - the five words differ in what they write, not in how they read and refuse.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Applied, ChangeRef, Refusal, kinds};
use fs_kernel_interfaces::object::Stamped;

use crate::{RecordUnit, ResolvedKind, Stored};

pub(crate) fn bad(detail: &str) -> Refusal {
    Refusal::saying(&kinds::BAD_ARGUMENTS, detail)
}

/// The one answer for a record that is not there, not shown, or in the wrong place (trash or not).
pub(crate) fn unknown() -> Refusal {
    Refusal::saying(&kinds::UNKNOWN_RECORD, "unknown-record")
}

/// An argument whose name starts with `about.` tries to say a fact itself: refused before anything is read.
pub(crate) fn refuse_faked(sent: &Stamped) -> Result<(), Refusal> {
    let faked = sent
        .command()
        .what
        .args
        .iter()
        .any(|a| a.path.starts_with("about."));
    if faked {
        Err(bad("an argument may not name a fact"))
    } else {
        Ok(())
    }
}

/// The record the command names, as stored now. A caller that expects a revision and sees another one gets `conflict`
/// before anything is asked or written.
pub(crate) async fn read<U: RecordUnit + ?Sized>(
    unit: &U,
    sent: &Stamped,
) -> Result<Stored, Refusal> {
    let what = &sent.command().what;
    let id = what
        .record
        .as_deref()
        .filter(|id| !id.is_empty())
        .ok_or_else(|| bad("the command names one record"))?;
    let stored = unit.get(id).await?.ok_or_else(unknown)?;
    if what
        .expect
        .as_ref()
        .is_some_and(|token| token.wire() != stored.revision)
    {
        return Err(Refusal::saying(&kinds::CONFLICT, "the record changed"));
    }
    Ok(stored)
}

/// The parts `stored` owns, ONE level deep (a part's own parts are not followed here; a clone refuses `clone-deep-part` when there are any), as stored now (a part that is gone is skipped).
pub(crate) async fn owned_parts<U: RecordUnit + ?Sized>(
    unit: &U,
    kind: &ResolvedKind,
    stored: &Stored,
) -> Result<Vec<Stored>, Refusal> {
    let mut parts = Vec::new();
    for field in kind.owned() {
        for id in stored.fields.get(field).into_iter().flatten() {
            if let Some(part) = unit.get(id).await? {
                parts.push(part);
            }
        }
    }
    Ok(parts)
}

/// Like [`owned_parts`], for a clone: a listed part that is neither live nor in the trash (`get` says `None`: gone, or hidden as
/// "not there") refuses the WHOLE clone `clone-unreadable-field`, never a silent copy without it.
pub(crate) async fn every_owned_part<U: RecordUnit + ?Sized>(
    unit: &U,
    kind: &ResolvedKind,
    stored: &Stored,
) -> Result<Vec<Stored>, Refusal> {
    let mut parts = Vec::new();
    for field in kind.owned() {
        for id in stored.fields.get(field).into_iter().flatten() {
            let part = unit
                .get(id)
                .await?
                .ok_or_else(|| Refusal::saying(&kinds::FORBIDDEN, "clone-unreadable-field"))?;
            parts.push(part);
        }
    }
    Ok(parts)
}

/// The answer of a done word: the record, a text saying what was done, the change to undo.
pub(crate) fn applied(sent: &Stamped, record: &str, change: ChangeRef) -> Applied {
    let mut done = Applied::default();
    record.clone_into(&mut done.record);
    done.text = format!("{}-done", sent.command().what.command.replace('.', "-"));
    done.change = Some(change);
    done
}
