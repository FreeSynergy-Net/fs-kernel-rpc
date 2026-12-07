//! The read words of the set `records.read` (`get`, `list`, `search`), served once for every module.
//!
//! Pattern: Protection Proxy ([`PageDoor`]) + Strategy ([`ReadWord`], one object per function word in a registry).
//! Interface only: the three objects and their place in `Guarded` are the next package (the cut names it). Nothing here can be
//! called by a module yet.

use fs_interfaces::module::{Applied, Invocation, Page, PageQuery, Refusal};
use fs_interfaces::object::{Keyed, Reply};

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
    /// The filter leaf kind a search text is asked with; it is one of the `filters` the list form declares. `None` = the
    /// kind cannot be searched (`search` is declared absent).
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
/// Rules (rows of the conformance kit): the answer names and counts only records that are on the page the door gave; a
/// refusal of the door is passed on unchanged; an argument the word does not know fails the whole command.
pub trait ReadWord: Keyed {
    /// The query for the command `asked` on a kind served by `forms`.
    ///
    /// # Errors
    /// `bad-arguments` 400: an unknown, doubled or missing argument, or an `expect` / `step` on a read; `unsupported` 501:
    /// `search` on a kind without a search leaf.
    #[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
    fn query(&self, forms: &ReadForms, asked: &Invocation) -> Result<PageQuery, Refusal>;

    /// The answer of the command for the page the door gave.
    ///
    /// # Errors
    /// `unknown-record` 404: `get`, and the page holds no record (not there, or not shown to this asker - the same answer).
    #[allow(clippy::result_large_err)]
    fn answer(&self, asked: &Invocation, page: &Page) -> Result<Applied, Refusal>;
}
