//! The write words.
//!
//! Pattern: Strategy - one small object per word; see [`RecordWord`]. Which `delete` runs (into the trash, or for good) is the set
//! the kind joined: a kind that joined `restore` trashes. Owned parts go in the SAME batch as their owner.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Applied, Refusal};
use fs_kernel_interfaces::object::{Keyed, Reply, Stamped};

use crate::ask::ask;
use crate::edit::{changes, merged};
use crate::flow::{applied, bad, owned_parts, read, refuse_faked, unknown};
use crate::word_key::{self, WordKey};
use crate::{Fields, RecordUnit, RecordWord, ResolvedKind, Stored, Write, WriteKind};

/// The words (the five of life and the five shared ones of the second wave), for one unit type; the host registers one handler per word and kind.
#[must_use]
pub fn record_words<U: RecordUnit + ?Sized + 'static>() -> Vec<Box<dyn RecordWord<U>>> {
    vec![
        Box::new(Create),
        Box::new(Update),
        Box::new(Delete),
        Box::new(Restore),
        Box::new(Purge),
        Box::new(crate::clone_word::Clone),
        Box::new(crate::link_word::Link),
        Box::new(crate::link_word::Unlink),
        Box::new(crate::state_word::Archive),
        Box::new(crate::state_word::Unarchive),
    ]
}

/// The batch that does `kind` to the record and to every part it owns, each at the revision it was read at.
fn with_parts(stored: &Stored, parts: &[Stored], kind: impl Fn() -> WriteKind) -> Vec<Write> {
    std::iter::once(stored)
        .chain(parts)
        .map(|s| Write::on(&s.id, &s.revision, kind()))
        .collect()
}

async fn trash_or_remove<U: RecordUnit + ?Sized>(
    word: &WordKey,
    kind: &ResolvedKind,
    unit: &U,
    sent: &Stamped,
    to: impl Fn(&ResolvedKind) -> WriteKind,
    wanted: impl Fn(&Stored) -> bool,
) -> Result<Applied, Refusal> {
    refuse_faked(sent)?;
    let stored = read(unit, sent).await?;
    if !wanted(&stored) {
        return Err(unknown());
    }
    ask(kind, word, Some(&stored), None, sent).await?;
    let parts = owned_parts(unit, kind, &stored).await?;
    let change = unit.write(with_parts(&stored, &parts, || to(kind))).await?;
    Ok(applied(sent, &stored.id, change))
}

struct Create;

impl Keyed for Create {
    fn key(&self) -> &'static str {
        word_key::CREATE.name()
    }
}

impl<U: RecordUnit + ?Sized> RecordWord<U> for Create {
    fn run<'a>(
        &'a self,
        kind: &'a ResolvedKind,
        unit: &'a U,
        sent: &'a Stamped,
    ) -> Reply<'a, Applied> {
        Box::pin(async move {
            refuse_faked(sent)?;
            if sent.command().what.record.is_some() {
                return Err(bad("a create names no record"));
            }
            let fields = merged(kind, &Fields::new(), &changes(kind, sent)?)?;
            ask(kind, &word_key::CREATE, None, Some(&fields), sent).await?;
            let change = unit.write(vec![Write::create(fields)]).await?;
            let id = change.object.clone();
            Ok(applied(sent, &id, change))
        })
    }
}

struct Update;

impl Keyed for Update {
    fn key(&self) -> &'static str {
        word_key::UPDATE.name()
    }
}

impl<U: RecordUnit + ?Sized> RecordWord<U> for Update {
    fn run<'a>(
        &'a self,
        kind: &'a ResolvedKind,
        unit: &'a U,
        sent: &'a Stamped,
    ) -> Reply<'a, Applied> {
        Box::pin(async move {
            refuse_faked(sent)?;
            // a lost update is never silent: the caller says which revision it saw
            if sent.command().what.expect.is_none() {
                return Err(bad("an update names the revision it saw"));
            }
            let stored = read(unit, sent).await?;
            if stored.trashed {
                return Err(unknown());
            }
            let edit = changes(kind, sent)?;
            let proposed = merged(kind, &stored.fields, &edit)?;
            ask(
                kind,
                &word_key::UPDATE,
                Some(&stored),
                Some(&proposed),
                sent,
            )
            .await?;
            let write = Write::on(&stored.id, &stored.revision, WriteKind::Update(edit));
            let change = unit.write(vec![write]).await?;
            Ok(applied(sent, &stored.id, change))
        })
    }
}

struct Delete;

impl Keyed for Delete {
    fn key(&self) -> &'static str {
        word_key::DELETE.name()
    }
}

impl<U: RecordUnit + ?Sized> RecordWord<U> for Delete {
    fn run<'a>(
        &'a self,
        kind: &'a ResolvedKind,
        unit: &'a U,
        sent: &'a Stamped,
    ) -> Reply<'a, Applied> {
        Box::pin(trash_or_remove(
            &word_key::DELETE,
            kind,
            unit,
            sent,
            |kind| {
                if kind.joins(word_key::RESTORE.name()) {
                    WriteKind::Trash(true)
                } else {
                    WriteKind::Remove
                }
            },
            |stored| !stored.trashed,
        ))
    }
}

struct Restore;

impl Keyed for Restore {
    fn key(&self) -> &'static str {
        word_key::RESTORE.name()
    }
}

impl<U: RecordUnit + ?Sized> RecordWord<U> for Restore {
    fn run<'a>(
        &'a self,
        kind: &'a ResolvedKind,
        unit: &'a U,
        sent: &'a Stamped,
    ) -> Reply<'a, Applied> {
        Box::pin(trash_or_remove(
            &word_key::RESTORE,
            kind,
            unit,
            sent,
            |_| WriteKind::Trash(false),
            |stored| stored.trashed,
        ))
    }
}

struct Purge;

impl Keyed for Purge {
    fn key(&self) -> &'static str {
        word_key::PURGE.name()
    }
}

impl<U: RecordUnit + ?Sized> RecordWord<U> for Purge {
    fn run<'a>(
        &'a self,
        kind: &'a ResolvedKind,
        unit: &'a U,
        sent: &'a Stamped,
    ) -> Reply<'a, Applied> {
        Box::pin(async move {
            refuse_faked(sent)?;
            let stored = read(unit, sent).await?;
            if !stored.trashed {
                return Err(unknown());
            }
            ask(kind, &word_key::PURGE, Some(&stored), None, sent).await?;
            let parts = owned_parts(unit, kind, &stored).await?;
            let change = unit
                .write(with_parts(&stored, &parts, || WriteKind::Remove))
                .await?;
            for gone in std::iter::once(&stored).chain(&parts) {
                unit.purge(&gone.id).await?;
            }
            Ok(applied(sent, &stored.id, change))
        })
    }
}
