//! The read words of the set `records.read` (`get`, `list`, `search`), served once for every module.
//!
//! Pattern: Protection Proxy ([`PageDoor`]) + Strategy ([`ReadWord`], one object per function word in a registry).
//! `Guarded` holds them (the objects are in `words.rs`); a module says which forms answer with
//! [`Guarded::readable`](crate::Guarded::readable) and writes no code of its own for a read.

use fs_kernel_interfaces::module::kinds;
use fs_kernel_interfaces::module::{Applied, Invocation, Page, PageQuery, Refusal};
use fs_kernel_interfaces::object::{Keyed, Reply};

/// Pattern: Protection Proxy - the ONE screened way to the records of a module for one connection: the read step of the seat,
/// the declared filters, the module's page reader, then the rules strike records and fields and take the counts away. Its
/// only implementation is the read path of `Guarded` that `FormSource.page` uses; a read word holds nothing else, so it
/// cannot read past the screen.
pub trait PageDoor {
    /// One page, as the window of this connection would get it.
    fn read(&self, query: PageQuery) -> Reply<'_, Page>;
}

/// Pattern: Value Object - which forms of a module answer the read words of ONE kind, from its declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReadForms {
    /// The form that lists the records of the kind (`rows@1.0.0`).
    pub list: String,
    /// The form that shows one record, read with the record id as scope (`single-record@1.2.0`).
    pub record: String,
    /// The filter leaf kind a search text is asked with; it is one of the `filters` the list form declares and takes ONE
    /// argument, `text`. `None` = the kind cannot be searched (`search` is declared absent).
    pub search: Option<String>,
}

impl ReadForms {
    /// The forms of one kind; no search leaf.
    #[must_use]
    pub fn new(list: &str, record: &str) -> Self {
        Self {
            list: list.to_owned(),
            record: record.to_owned(),
            search: None,
        }
    }
}

/// Pattern: Strategy - ONE function word of `records.read` ([`Keyed::key`] = the word: `get`, `list`, `search`). It turns a
/// command into a query of the [`PageDoor`] and the page into the short answer of a command; it reads nothing itself.
///
/// Rules (rows of the conformance tests): the answer names and counts only records that are on the page the door gave; a
/// refusal of the door is passed on unchanged unless it could tell more than the answer does ([`refused`](Self::refused));
/// an argument the word does not know fails the whole command.
pub trait ReadWord: Keyed {
    /// The query for the command `asked` on a kind served by `forms`.
    ///
    /// # Errors
    /// `bad-arguments` 400: an unknown, doubled or missing argument, or an `expect` / `step` on a read; `unsupported` 501:
    /// `search` on a kind without a search leaf.
    #[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
    fn query(&self, forms: &ReadForms, asked: &Invocation) -> Result<PageQuery, Refusal>;

    /// The ONE record the query is about, if the word is about one: the rules are asked about the command on THIS record.
    fn about<'a>(&self, _query: &'a PageQuery) -> Option<&'a str> {
        None
    }

    /// What leaves the door when the rules or the read refused.
    fn refused(&self, no: Refusal) -> Refusal {
        no
    }

    /// The answer of the command `asked` for the page the door gave. It does not see the query: the door calls
    /// [`answer_for`](Self::answer_for).
    ///
    /// # Errors
    /// `unknown-record` 404: `get`, and the page does not hold the record (not there, or not shown to this asker - the same
    /// answer).
    #[allow(clippy::result_large_err)]
    fn answer(&self, asked: &Invocation, page: &Page) -> Result<Applied, Refusal>;

    /// The answer of the command `asked` for the page the door gave for `query`; the door calls this one. A word that
    /// takes anything (a record, an argument, a scope, a filter, a limit) writes its own. The default hands only a bare
    /// command on to [`answer`](Self::answer), which could not honour more.
    ///
    /// # Errors
    /// Default: `unsupported` 501 if the command or the query holds more than its name and the form; else those of
    /// [`answer`](Self::answer).
    #[allow(clippy::result_large_err)]
    fn answer_for(
        &self,
        asked: &Invocation,
        query: &PageQuery,
        page: &Page,
    ) -> Result<Applied, Refusal> {
        let mut bare = PageQuery::default();
        bare.form.clone_from(&query.form);
        if *query != bare
            || asked.record.is_some()
            || !asked.args.is_empty()
            || asked.expect.is_some()
            || asked.step.is_some()
        {
            return Err(Refusal::saying(&kinds::UNSUPPORTED, "read-word"));
        }
        self.answer(asked, page)
    }
}
