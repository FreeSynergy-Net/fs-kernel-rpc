//! The three function words of `records.read`, once for every module.
//!
//! Pattern: Strategy - one object per word, found in a fixed registry by its key. Each only builds a query and reads a page it
//! was given; none holds a door or a module. Deviation: the registry is a constant (the set is closed by `function-sets.txt`).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::kinds;
use fs_kernel_interfaces::module::{Applied, Invocation, Page, PageQuery, Refusal, Value};
use fs_kernel_interfaces::object::{ConditionSpec, Keyed};

use super::{ReadForms, ReadWord};

const WORDS: &[&dyn ReadWord] = &[&Get, &List, &Search];

/// The object of the function `word`; `None`: the door has none (the call is `unsupported`).
pub(crate) fn word(word: &str) -> Option<&'static dyn ReadWord> {
    WORDS.iter().copied().find(|w| w.key() == word)
}

fn bad(detail: &str) -> Refusal {
    Refusal::saying(&kinds::BAD_ARGUMENTS, detail)
}

/// The one answer of `get` for everything it does not show: not there, struck, hidden, refused.
fn unknown() -> Refusal {
    Refusal::saying(&kinds::UNKNOWN_RECORD, "unknown-record")
}

/// The arguments of `asked` in the order of `known`. Anything else - another name, a name twice, an `expect` or a `step` -
/// fails the whole command. The text of the caller is not repeated in the refusal.
fn arguments<'a, const N: usize>(
    asked: &'a Invocation,
    known: [&str; N],
) -> Result<[Option<&'a str>; N], Refusal> {
    if asked.expect.is_some() || asked.step.is_some() {
        return Err(bad("a read takes no expect and no step"));
    }
    let mut found = [None; N];
    for argument in &asked.args {
        let place = known.iter().position(|name| *name == argument.path);
        let place = place.ok_or_else(|| bad("an unknown argument"))?;
        if found[place].replace(argument.text.as_str()).is_some() {
            return Err(bad("an argument twice"));
        }
    }
    Ok(found)
}

/// A query for the list of `forms`; `limit` is "at most" (the door lowers it), `None` the default of the module. There is no
/// cursor: the short answer of a command hands none out; whoever wants the next page reads with `page`.
fn listing(
    forms: &ReadForms,
    asked: &Invocation,
    limit: Option<&str>,
) -> Result<PageQuery, Refusal> {
    if asked.record.is_some() {
        return Err(bad("this word is about no record"));
    }
    let mut query = PageQuery::default();
    forms.list.clone_into(&mut query.form);
    if let Some(limit) = limit {
        query.limit = limit.parse().map_err(|_| bad("limit is not a number"))?;
    }
    Ok(query)
}

/// How many records the page of THIS call holds, and whether the door gave a cursor - never a count of the store.
fn counted(asked: &Invocation, page: &Page) -> Applied {
    let more = if page.next.is_empty() { "" } else { ":more" };
    let mut done = Applied::default();
    done.text = format!(
        "{}:{}{more}",
        asked.command.replace('.', "-"),
        page.records.len()
    );
    done
}

/// `get`: the record named by the command (or its argument `id`) is shown to this asker.
struct Get;

impl Keyed for Get {
    fn key(&self) -> &'static str {
        "get"
    }
}

impl ReadWord for Get {
    fn query(&self, forms: &ReadForms, asked: &Invocation) -> Result<PageQuery, Refusal> {
        let [id] = arguments(asked, ["id"])?;
        let id = match (asked.record.as_deref(), id) {
            (Some(id), None) | (None, Some(id)) if !id.is_empty() => id,
            _ => return Err(bad("get takes one record")),
        };
        let mut query = PageQuery::default();
        forms.record.clone_into(&mut query.form);
        id.clone_into(&mut query.scope);
        query.limit = 1;
        Ok(query)
    }

    fn about<'a>(&self, query: &'a PageQuery) -> Option<&'a str> {
        Some(&query.scope)
    }

    /// Every refusal below 500 is the same one: a module that refuses an unknown scope and a rule that refuses a record that
    /// is there must not be told apart.
    fn refused(&self, no: Refusal) -> Refusal {
        if no.status().code() < 500 {
            unknown()
        } else {
            no
        }
    }

    /// Without the query there is no record to look for: nothing is found.
    fn answer(&self, _: &Invocation, _: &Page) -> Result<Applied, Refusal> {
        Err(unknown())
    }

    fn answer_for(
        &self,
        asked: &Invocation,
        query: &PageQuery,
        page: &Page,
    ) -> Result<Applied, Refusal> {
        if !page.records.iter().any(|r| r.id == query.scope) {
            return Err(unknown());
        }
        let of = asked.command.rsplit_once('.').map_or("", |(kind, _)| kind);
        let mut done = Applied::default();
        query.scope.clone_into(&mut done.record);
        done.text = format!("{}-found", of.replace('.', "-"));
        Ok(done)
    }
}

/// `list`: the first page of the list form.
struct List;

impl Keyed for List {
    fn key(&self) -> &'static str {
        "list"
    }
}

impl ReadWord for List {
    fn query(&self, forms: &ReadForms, asked: &Invocation) -> Result<PageQuery, Refusal> {
        let [limit] = arguments(asked, ["limit"])?;
        listing(forms, asked, limit)
    }

    fn answer(&self, asked: &Invocation, page: &Page) -> Result<Applied, Refusal> {
        Ok(counted(asked, page))
    }

    /// The page is the one of the query, so the arguments are honoured already.
    fn answer_for(
        &self,
        asked: &Invocation,
        _: &PageQuery,
        page: &Page,
    ) -> Result<Applied, Refusal> {
        self.answer(asked, page)
    }
}

/// `search`: `list` under a `where` of the ONE declared leaf, asked by the door about the cut records only.
struct Search;

impl Keyed for Search {
    fn key(&self) -> &'static str {
        "search"
    }
}

impl ReadWord for Search {
    fn query(&self, forms: &ReadForms, asked: &Invocation) -> Result<PageQuery, Refusal> {
        let [text, limit] = arguments(asked, ["text", "limit"])?;
        let leaf = forms.search.as_ref();
        let leaf = leaf.ok_or_else(|| Refusal::saying(&kinds::UNSUPPORTED, "search"))?;
        let text = text.filter(|t| !t.trim().is_empty());
        let text = text.ok_or_else(|| bad("search takes a text"))?;
        let mut spec = ConditionSpec::default();
        leaf.clone_into(&mut spec.kind);
        spec.args = vec![Value::new("text", text.trim())];
        Ok(listing(forms, asked, limit)?.only(spec))
    }

    fn answer(&self, asked: &Invocation, page: &Page) -> Result<Applied, Refusal> {
        Ok(counted(asked, page))
    }

    /// The page is the one of the query, so the arguments are honoured already.
    fn answer_for(
        &self,
        asked: &Invocation,
        _: &PageQuery,
        page: &Page,
    ) -> Result<Applied, Refusal> {
        self.answer(asked, page)
    }
}
