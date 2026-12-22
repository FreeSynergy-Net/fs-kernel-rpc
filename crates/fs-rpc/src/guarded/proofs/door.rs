//! The door around the table: what is asked before a proof is issued, and who a redeem comes from.
//!
//! Pattern: Template Method as a wrapper - the same door as the read it proves (seat, profile, the module's record form,
//! the rules for that record), written once. Deviation: it asks the module AND the rules every time, also when the first
//! answer already says no, so an unseen record and an unknown one take the same steps.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_kernel_interfaces::module::kinds;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use fs_kernel_interfaces::module::{Ask, Context, ModuleCore, PageQuery, Refusal, TargetType};
use fs_kernel_interfaces::object::{PROVABLE, Proof, ProofAsk, Redeem, Sight, not_shown};

use super::super::conn_state::Conn;
use super::super::ruled::passes;
use super::super::wire::NAME;
use super::super::{Guarded, READ_COMMAND, Seat};
use super::table::{Asker, Table};
use crate::handled::ReadForms;
use fs_kernel_types::{CheckedName as _, KindName, Utc};

/// The kinds a module proves and shows, each with the form that shows ONE record of it.
pub(in super::super) type RecordForms = Rc<RefCell<BTreeMap<String, String>>>;

/// The one table of a module and the kinds it proves.
#[derive(Default)]
pub(in super::super) struct Proofs {
    pub(super) table: RefCell<Table>,
    /// Shared with every connection (the door reads its own records); the table is not.
    pub(in super::super) forms: RecordForms,
}

impl Proofs {
    /// The kinds proofs are issued for.
    pub(super) fn kinds(&self) -> Vec<KindName> {
        let forms = self.forms.borrow();
        forms
            .keys()
            .filter_map(|k| KindName::parse(k).ok())
            .collect()
    }

    /// The redeem of a link held by the module `held_by` over `seat`. A run seat, no seat and an empty key are no identity.
    pub(super) fn redeem(
        &self,
        held_by: &str,
        seat: Option<&Seat>,
        redeem: &Redeem,
    ) -> Result<Sight, Refusal> {
        let identity = seat.filter(|s| s.run().is_none()).map(|_| held_by);
        let identity = identity.filter(|key| !key.is_empty());
        self.table
            .borrow_mut()
            .redeem(identity, redeem)
            .ok_or_else(not_shown)
    }
}

impl<M: ModuleCore> Guarded<M> {
    /// Let this module prove that an asker may see a record of `kind`: `forms.record` is the form that shows ONE record,
    /// read with the record id as scope. The form holds records of `kind` only. A kind that is not named here is proven
    /// to nobody (`unsupported`). A `sees` parameter that names a record of `kind` in a command of THIS module is checked at
    /// the same read door, without a proof. Called by the composition root, before it hands out links.
    #[must_use]
    pub fn provable(self, kind: &str, forms: &ReadForms) -> Self {
        self.proofs
            .forms
            .borrow_mut()
            .insert(kind.to_owned(), forms.record.clone());
        self
    }
}

impl<M: ModuleCore> Conn<M> {
    /// The read door of ONE record, the same for `prove` and for a `sees` parameter of an own kind: the profile of the
    /// seat, then the record form of the module AND the rules, both asked every time.
    ///
    /// # Errors
    /// `not-shown`: outside the profile, not seen or not there.
    pub(super) async fn read_door(
        &self,
        cx: &Context,
        kind: &KindName,
        form: String,
        record: &str,
        at: Utc,
    ) -> Result<(), Refusal> {
        // A record is a name of the bounds table, whether a proof or a `sees` parameter names it.
        NAME.admit(record.len()).map_err(|_| not_shown())?;
        self.seat_clears(READ_COMMAND, at)
            .await
            .map_err(|_| not_shown())?;
        let mut query = PageQuery::default();
        query.form = form;
        // The form holds records of `kind` only: the ask names that type.
        query.source_type = TargetType::parse(kind.as_str());
        record.clone_into(&mut query.scope);
        query.limit = 1;
        let page = self.core.page(cx, query).await;
        let there = page.is_ok_and(|p| p.records.iter().any(|r| r.id == record));
        // The read right of `Guarded::screen`, asked for the named record whether the module showed it or not.
        let seen = passes(
            self.core.rules(),
            &Ask::new(cx, READ_COMMAND, Some(record), at),
        ) & self.seat_shows(record);
        if there & seen {
            Ok(())
        } else {
            Err(not_shown())
        }
    }

    /// Issue a proof to the asker of this connection (rule 1). Every run seat is refused (version 1).
    ///
    /// # Errors
    /// `not-shown`: no seat, a run, outside the profile, not seen or not there; `unsupported` 501: the module proves
    /// nothing of this kind; `too-many-proofs` 429: the cap.
    pub(in super::super) async fn prove_steps(
        &self,
        proofs: &Proofs,
        ask: ProofAsk,
    ) -> Result<Proof, Refusal> {
        let Some(seat) = self.seat.as_deref().filter(|s| s.run().is_none()) else {
            return Err(not_shown());
        };
        let (sight, audience) = (ask.sight().clone(), ask.audience().to_owned());
        let Some(form) = proofs.forms.borrow().get(sight.kind().as_str()).cloned() else {
            return Err(Refusal::saying(&kinds::UNSUPPORTED, "prove"));
        };
        // The audience is kept in the table: empty or beyond the bounds is nobody.
        let nobody = audience.is_empty() || NAME.admit(audience.len()).is_err();
        if !PROVABLE.contains(&sight.word()) || nobody {
            return Err(not_shown());
        }
        let (cx, at) = (seat.context(), self.clock.now());
        self.read_door(&cx, sight.kind(), form, sight.record(), at)
            .await?;
        let asker = Asker {
            actor: cx.actor(),
            person: cx.person().clone(),
            connection: cx.link().clone(),
        };
        proofs.table.borrow_mut().issue(sight, audience, asker)
    }
}
