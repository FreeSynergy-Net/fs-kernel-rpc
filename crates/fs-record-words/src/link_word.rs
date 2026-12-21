//! The words `link` and `unlink`: an EXISTING object is put into a reference field of the holder, or taken out again (AS2 `Add` /
//! `Remove` of an object that is already there; no copy, no new id).
//!
//! Pattern: Strategy (two `RecordWord`s over one shared check). Floors, all fail closed: a link grants NOTHING and writes only the
//! holder; a target that is hidden, deleted or not there is the SAME answer (`unknown-record`); only a field the sheet lists as
//! `linking` takes links, never an owned or a read-only one (a link must not become ownership); `unlink` never touches the target.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{AiAccess, Applied, Refusal, kinds};
use fs_kernel_interfaces::object::{CheckedName as _, Keyed, Reply, Stamped};
use fs_types::{BasicType, BasicValue, Reference};

use crate::ask::ask;
use crate::edit::merged;
use crate::flow::{applied, bad, read, refuse_faked, unknown};
use crate::{Fields, RecordUnit, RecordWord, ResolvedKind, Stored, Write, WriteKind};

pub(crate) struct Link;
pub(crate) struct Unlink;

/// What a link command names, checked ONCE: the holder's field and the typed target.
struct Named {
    field: String,
    target: Reference,
}

fn named(kind: &ResolvedKind, word: &str, sent: &Stamped) -> Result<Named, Refusal> {
    refuse_faked(sent)?;
    if !kind.joins(word) {
        return Err(unknown());
    }
    let [one] = sent.command().what.args.as_slice() else {
        return Err(bad("a link names one field and one object"));
    };
    let field = kind
        .description()
        .find_field(&one.path)
        .ok_or_else(|| bad("an unknown field"))?;
    if field.basic != BasicType::Reference
        || field.read_only
        || !kind.links_into(&field.name)
        || kind.owned().contains(&field.name)
    {
        return Err(bad("a field that takes no links"));
    }
    let target = Reference::parse(&one.text).map_err(|_| bad("a link names an existing object"))?;
    Ok(Named {
        field: field.name.clone(),
        target,
    })
}

/// The values of `field` as typed references; a value that does not parse stays as it is and is never the target.
fn held(stored: &Stored, field: &str) -> Vec<(String, Option<Reference>)> {
    stored
        .fields
        .get(field)
        .into_iter()
        .flatten()
        .map(|v| (v.clone(), Reference::parse(v).ok()))
        .collect()
}

async fn put<U: RecordUnit + ?Sized>(
    kind: &ResolvedKind,
    unit: &U,
    sent: &Stamped,
    word: &str,
    stored: &Stored,
    field: &str,
    values: Vec<String>,
) -> Result<Applied, Refusal> {
    let mut edit = Fields::new();
    edit.insert(field.into(), values);
    let proposed = merged(kind, &stored.fields, &edit)?;
    ask(kind, word, Some(stored), Some(&proposed), sent).await?;
    // ONE write, on the holder only: the target is never written, so a link grants it nothing and takes nothing from it
    let write = Write::on(&stored.id, &stored.revision, WriteKind::Update(edit));
    let change = unit.write(vec![write]).await?;
    Ok(applied(sent, &stored.id, change))
}

impl Keyed for Link {
    fn key(&self) -> &'static str {
        "link"
    }
}

impl<U: RecordUnit + ?Sized> RecordWord<U> for Link {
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
            let asked = named(kind, "link", sent)?;
            let stored = read(unit, sent).await?;
            if stored.anchor {
                return Err(Refusal::saying(&kinds::FORBIDDEN, "link-anchor"));
            }
            if stored.trashed {
                return Err(unknown());
            }
            let seen = unit.target(&asked.target).await?.ok_or_else(unknown)?;
            let field = kind
                .description()
                .find_field(&asked.field)
                .ok_or_else(unknown)?;
            if !field.target.is_empty() && field.target != seen.kind.as_str() {
                return Err(bad("a kind this field does not take"));
            }
            if Reference::parse(&stored.id).is_ok_and(|me| me == asked.target) {
                return Err(bad("a record is not linked to itself"));
            }
            let mut values = held(&stored, &asked.field);
            if values
                .iter()
                .any(|(_, r)| r.as_ref() == Some(&asked.target))
            {
                return Err(bad("already linked"));
            }
            if !field.multiple && !values.is_empty() {
                return Err(bad("a one-value field is already filled"));
            }
            values.push((asked.target.canonical(), None));
            let texts = values.into_iter().map(|(t, _)| t).collect();
            put(kind, unit, sent, "link", &stored, &asked.field, texts).await
        })
    }
}

impl Keyed for Unlink {
    fn key(&self) -> &'static str {
        "unlink"
    }
}

impl<U: RecordUnit + ?Sized> RecordWord<U> for Unlink {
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
            // the target is NOT read: a deleted or hidden one is exactly what is offered for unlink
            let asked = named(kind, "unlink", sent)?;
            let stored = read(unit, sent).await?;
            if stored.anchor {
                return Err(Refusal::saying(&kinds::FORBIDDEN, "link-anchor"));
            }
            if stored.trashed {
                return Err(unknown());
            }
            let values = held(&stored, &asked.field);
            let rest: Vec<String> = values
                .iter()
                .filter(|(_, r)| r.as_ref() != Some(&asked.target))
                .map(|(t, _)| t.clone())
                .collect();
            if rest.len() == values.len() {
                return Err(bad("not linked"));
            }
            put(kind, unit, sent, "unlink", &stored, &asked.field, rest).await
        })
    }
}
