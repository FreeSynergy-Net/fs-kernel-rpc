//! The words `archive` and `unarchive`: a STATE of the record, not the trash.
//!
//! Pattern: Strategy (two `RecordWord`s, `Archive` and `Unarchive`, over one function). An archived record is out of the default lists but still readable and
//! linkable; the trash is another state and the two never hide each other. Floors, fail closed: the words write the one index field
//! of ONE record (nothing widens); a record in the trash is not archived (it is `unknown-record`, as for every shared word); the
//! anchor record is never archived; a rule of the kind may refuse.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{AiAccess, Applied, Refusal, kinds};
use fs_kernel_interfaces::object::{Keyed, Reply, Stamped};

use crate::ask::ask;
use crate::flow::{applied, bad, read, refuse_faked, unknown};
use crate::word_key::{self, WordKey};
use crate::{RecordUnit, RecordWord, ResolvedKind, Write, WriteKind};

pub(crate) struct Archive;
pub(crate) struct Unarchive;

impl Keyed for Archive {
    fn key(&self) -> &'static str {
        word_key::ARCHIVE.name()
    }
}

impl Keyed for Unarchive {
    fn key(&self) -> &'static str {
        word_key::UNARCHIVE.name()
    }
}

/// The one function of both words: set (`archiving`) or clear the index field `archived` of ONE record.
async fn set_state<U: RecordUnit + ?Sized>(
    word: &WordKey,
    archiving: bool,
    kind: &ResolvedKind,
    unit: &U,
    sent: &Stamped,
) -> Result<Applied, Refusal> {
    refuse_faked(sent)?;
    if !kind.joins(word.name()) {
        return Err(unknown());
    }
    if !sent.command().what.args.is_empty() {
        return Err(bad("archive-no-values"));
    }
    let stored = read(unit, sent).await?;
    if stored.trashed {
        return Err(unknown());
    }
    if archiving == stored.archived {
        return Err(bad(if archiving {
            "archive-already"
        } else {
            "archive-not"
        }));
    }
    if archiving && stored.anchor {
        return Err(Refusal::saying(&kinds::FORBIDDEN, "archive-anchor"));
    }
    ask(kind, word, Some(&stored), None, sent).await?;
    let write = Write::on(&stored.id, &stored.revision, WriteKind::Archive(archiving));
    let change = unit.write(vec![write]).await?;
    Ok(applied(sent, &stored.id, change))
}

impl<U: RecordUnit + ?Sized> RecordWord<U> for Archive {
    fn ai_access(&self) -> AiAccess {
        AiAccess::Barred
    }

    fn run<'a>(
        &'a self,
        kind: &'a ResolvedKind,
        unit: &'a U,
        sent: &'a Stamped,
    ) -> Reply<'a, Applied> {
        Box::pin(set_state(&word_key::ARCHIVE, true, kind, unit, sent))
    }
}

impl<U: RecordUnit + ?Sized> RecordWord<U> for Unarchive {
    fn ai_access(&self) -> AiAccess {
        AiAccess::Barred
    }

    fn run<'a>(
        &'a self,
        kind: &'a ResolvedKind,
        unit: &'a U,
        sent: &'a Stamped,
    ) -> Reply<'a, Applied> {
        Box::pin(set_state(&word_key::UNARCHIVE, false, kind, unit, sent))
    }
}
