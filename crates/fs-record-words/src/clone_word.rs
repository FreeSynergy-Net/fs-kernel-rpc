//! The word `clone`: a hard copy of one record, with the parts it owns, as ONE new record of the asker's.
//!
//! Pattern: Strategy (one `RecordWord`) + Composite (`get` of the source and its parts, then ONE copy batch; one undo unit). Floors, all
//! fail closed: nothing of the source's rights, audience, secrets, history, trash state or anchor flag travels; a field the asker may
//! not read refuses the WHOLE copy; the new record is made by the unit as the asker's own and as ONE own-layer record.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{AiAccess, Applied, Refusal, kinds};
use fs_kernel_interfaces::object::{CheckedName as _, Keyed, KindName, Reply, Stamped};

use crate::ask::ask;
use crate::copy::{CopyOf, PartCopy, Source};
use crate::edit::merged;
use crate::flow::{applied, bad, every_owned_part, read, refuse_faked, unknown};
use crate::word_key;
use crate::{Fields, RecordUnit, RecordWord, ResolvedKind, Stored, Write};

pub(crate) struct Clone;

/// The values that may be copied: never a field the program sets itself, a secret, a right or audience, or an owned part (the new
/// parts fill that one). The second answer says whether a secret had a value (the notice).
fn copyable(kind: &ResolvedKind, fields: &Fields, with_parts: bool) -> (Fields, bool) {
    let mut kept = Fields::new();
    let mut secret = false;
    for (name, values) in fields {
        let read_only = kind
            .description()
            .find_field(name)
            .is_none_or(|f| f.read_only);
        if kind.holds_secret(name) {
            secret |= values.iter().any(|v| !v.is_empty());
        } else if !read_only
            && !kind.rederived().contains(name)
            && (with_parts || !kind.owned().contains(name))
        {
            kept.insert(name.clone(), values.clone());
        }
    }
    (kept, secret)
}

fn source(stored: &Stored) -> Result<Source, Refusal> {
    Source::new(&stored.id).ok_or_else(unknown)
}

impl Keyed for Clone {
    fn key(&self) -> &'static str {
        word_key::CLONE.name()
    }
}

impl<U: RecordUnit + ?Sized> RecordWord<U> for Clone {
    fn ai_access(&self) -> AiAccess {
        AiAccess::Barred
    }

    fn run<'a>(
        &'a self,
        kind: &'a ResolvedKind,
        unit: &'a U,
        sent: &'a Stamped,
    ) -> Reply<'a, Applied> {
        Box::pin(async move {
            refuse_faked(sent)?;
            if !kind.joins(word_key::CLONE.name()) {
                return Err(unknown());
            }
            if !sent.command().what.args.is_empty() {
                return Err(bad("clone-no-values"));
            }
            let stored = read(unit, sent).await?;
            if stored.trashed {
                return Err(unknown());
            }
            if stored.anchor {
                return Err(Refusal::saying(&kinds::FORBIDDEN, "clone-anchor"));
            }
            let (skipped, parts): (Vec<Stored>, Vec<Stored>) =
                every_owned_part(unit, kind, &stored)
                    .await?
                    .into_iter()
                    .partition(|p| p.trashed);
            // the whole record and every part must be fully readable: one hidden field refuses all, nothing is copied without it
            for one in std::iter::once(&stored).chain(&parts) {
                if !unit.readable(&one.id).await? {
                    return Err(Refusal::saying(&kinds::FORBIDDEN, "clone-unreadable-field"));
                }
            }
            let (fields, mut secret) = copyable(kind, &stored.fields, false);
            let mut copies = Vec::new();
            for field in kind.owned() {
                let target = kind
                    .description()
                    .find_field(field)
                    .and_then(|f| KindName::parse(&f.target).ok());
                let own = KindName::parse(&kind.description().name).ok();
                for part in stored.fields.get(field).into_iter().flatten() {
                    // every listed part was fetched above (a missing one refused the whole clone), a trashed one is named in the notice
                    let Some(part) = parts.iter().find(|p| &p.id == part) else {
                        continue;
                    };
                    // a part of another kind has another sheet (its own secrets and rights): not copied with this one's rules
                    if target.is_none() || target != own {
                        return Err(Refusal::saying(&kinds::FORBIDDEN, "clone-foreign-part"));
                    }
                    // parts of parts: refused, never a silent partial copy
                    if kind
                        .owned()
                        .iter()
                        .any(|f| part.fields.get(f).is_some_and(|v| !v.is_empty()))
                    {
                        return Err(Refusal::saying(&kinds::FORBIDDEN, "clone-deep-part"));
                    }
                    let (own, hid) = copyable(kind, &part.fields, false);
                    secret |= hid;
                    copies.push(PartCopy::new(field, source(part)?, own));
                }
            }
            // the rules and the required fields are asked of the state the copy would have (parts' ids are the unit's to make)
            let (proposed, _) = copyable(kind, &stored.fields, true);
            let proposed = merged(kind, &Fields::new(), &proposed)?;
            ask(kind, &word_key::CLONE, Some(&stored), Some(&proposed), sent).await?;
            let change = unit
                .write(vec![Write::copy(CopyOf::new(
                    source(&stored)?,
                    fields,
                    copies,
                ))])
                .await?;
            let made = change.object.clone();
            let mut done = applied(sent, &made, change);
            // tell, not hide: the answer names what was left out (text objects, a closed pair of notices)
            done.text = match (secret, skipped.is_empty()) {
                (false, true) => done.text,
                (true, true) => "clone-done-secret-empty".into(),
                (false, false) => "clone-done-skipped-trashed".into(),
                (true, false) => "clone-done-secret-empty-skipped-trashed".into(),
            };
            Ok(done)
        })
    }
}
