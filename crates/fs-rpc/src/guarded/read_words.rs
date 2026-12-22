//! A declared read word at the door: the same checks as any command, then the ONE screened read.
//!
//! Pattern: Registry (kind -> the forms that answer, filled by the maker; empty = nothing is answered) + Protection Proxy
//! (`PageDoor` over the connection). Deviation: none. The word never reaches `apply`, and it sees only the page that
//! `FormSource.page` of this connection would give.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_kernel_interfaces::module::kinds;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use fs_kernel_interfaces::module::{Applied, ModuleCore, Page, PageQuery, Refusal, TargetType};
use fs_kernel_interfaces::object::{Reply, Stamped};
use fs_kernel_types::{CheckedName as _, Utc};

use super::conn_state::Conn;
use super::{Guarded, Seat};
use crate::handled::{PageDoor, ReadForms, word};

/// The kinds whose read words are answered: ONE registry for all links of the module.
pub(super) type ReadKinds = Rc<RefCell<BTreeMap<String, ReadForms>>>;

impl<M: ModuleCore> Guarded<M> {
    /// Answer the read words (`get`, `list`, `search`) of the commands whose declared `object` is `kind` (`Person`), through
    /// `forms`. Both forms hold records of `kind` only; `forms.record` is read with the record id as scope. A kind that is not
    /// named here stays `unsupported`. Called by the maker, before links are handed out.
    #[must_use]
    pub fn readable(self, kind: &str, forms: &ReadForms) -> Self {
        self.reads
            .borrow_mut()
            .insert(kind.to_owned(), forms.clone());
        self
    }
}

impl<M: ModuleCore> PageDoor for Conn<M> {
    fn read(&self, query: PageQuery) -> Reply<'_, Page> {
        Box::pin(self.read_page(query))
    }
}

impl<M: ModuleCore> Conn<M> {
    /// The read word `function` of `stamped` (declared and admitted already): its arguments, the profile of the seat for this
    /// command, the rules of the module for it, then the door - which asks the profile and the rules for `form.read` again.
    pub(super) async fn word_steps(
        &self,
        seat: &Seat,
        function: &str,
        stamped: &Stamped,
        at: Utc,
    ) -> Result<Applied, Refusal> {
        let unanswered = || Refusal::saying(&kinds::UNSUPPORTED, "read-word");
        let asked = &stamped.command().what;
        let kind = &stamped.command().kind;
        let forms = self.reads.borrow().get(kind.as_str()).cloned();
        let forms = forms.ok_or_else(unanswered)?;
        let word = word(function).ok_or_else(unanswered)?;
        // The forms hold records of `kind` only: the ask names that type, so a module that serves one form key for two
        // types answers the right one.
        let mut query = word.query(&forms, asked)?;
        query.source_type = TargetType::parse(kind.as_str());
        self.ports.clears_stamp(seat, stamped).await?;
        let cx = stamped.who();
        // Both are asked every time, whatever the other says, as at `blob`: a record the rules refuse costs what one that
        // is not there costs, so the time does not tell them apart. A refusal of the rules comes before one of the read.
        let ruled = self.rules_allow(cx, &asked.command, word.about(&query), at);
        let read = self.read(query.clone()).await;
        let page = ruled.and(read).map_err(|no| word.refused(no))?;
        word.answer_for(asked, &query, &page)
    }
}
