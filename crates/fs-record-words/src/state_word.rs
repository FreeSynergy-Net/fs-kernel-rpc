//! The words `archive` and `unarchive`: a STATE of the record, not the trash.
//!
//! Pattern: Strategy (two `RecordWord`s over one function). An archived record is out of the default lists but still readable and
//! linkable; the trash is another state and the two never hide each other. Floors, fail closed: the words write the one index field
//! of ONE record (nothing widens); a record in the trash is not archived (it is `unknown-record`, as for every shared word); the
//! anchor record is never archived; a rule of the kind may refuse.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{AiAccess, Applied, Refusal, kinds};
use fs_kernel_interfaces::object::{Keyed, Reply, Stamped};

use crate::ask::ask;
use crate::flow::{applied, bad, read, refuse_faked, unknown};
use crate::{RecordUnit, RecordWord, ResolvedKind, Write, WriteKind};

pub(crate) struct Archive(pub(crate) bool);

impl Keyed for Archive {
    fn key(&self) -> &'static str {
        if self.0 { "archive" } else { "unarchive" }
    }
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
        Box::pin(async move {
            let word = self.key();
            refuse_faked(sent)?;
            if !kind.joins(word) {
                return Err(unknown());
            }
            if !sent.command().what.args.is_empty() {
                return Err(bad("an archive takes no values"));
            }
            let stored = read(unit, sent).await?;
            if stored.trashed {
                return Err(unknown());
            }
            if self.0 == stored.archived {
                return Err(bad(if self.0 {
                    "already archived"
                } else {
                    "not archived"
                }));
            }
            if self.0 && stored.anchor {
                return Err(Refusal::saying(&kinds::FORBIDDEN, "archive-anchor"));
            }
            ask(kind, word, Some(&stored), None, sent).await?;
            let write = Write::on(&stored.id, &stored.revision, WriteKind::Archive(self.0));
            let change = unit.write(vec![write]).await?;
            Ok(applied(sent, &stored.id, change))
        })
    }
}
