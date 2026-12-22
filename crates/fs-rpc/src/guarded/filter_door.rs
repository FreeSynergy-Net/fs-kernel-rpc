//! The filter in the door: a `where` is asked about the CUT records, it is never handed to a module.
//!
//! Pattern: Registry (two laid together for one build: the door's combinators over the leaf makers of the module) + Null
//! Object (the bus that refuses everything). Deviation: only the reading side is laid together ([`Makers`]); no maker
//! holds the module, and nothing of a build outlives it.
//!
//! A leaf learns about a record only what this asker is given: `about.record` and one `about.value.<path>` per shown value.
//! A hidden field has no fact, so the leaf answers `Open`, and only `Yes` keeps a record (`not` does not flip `Open`).
//! `about.kind` is NOT bound: nothing says the kind of a record yet, and the door does not guess it.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_kernel_interfaces::module::kinds;
use std::rc::Rc;

use fs_kernel_interfaces::module::{
    Applied, ModuleRead, Page, PageQuery, RecordView, Refusal, Value,
};
use fs_kernel_interfaces::object::{
    ABOUT_RECORD, Answer, Command, Condition, ConditionMaker, ConditionSpec, Dispatch, Makers,
    Node, Registry, Reply, TreeAsk, register_combinators,
};
use fs_kernel_types::{KindName, Utc};

use super::where_wire::within;

/// The prefix of the fact "this shown field of the record".
const ABOUT_VALUE: &str = "about.value.";

/// This form cannot be filtered.
fn unfilterable() -> Refusal {
    Refusal::saying(&kinds::UNSUPPORTED, "this form cannot be filtered")
}

fn not_a_filter() -> Refusal {
    Refusal::saying(&kinds::BAD_ARGUMENTS, "not a filter of this form")
}

/// Pattern: Specification - the `where` of one call, with what builds it.
pub(super) struct Sieve<M> {
    spec: ConditionSpec,
    combinators: Registry<dyn ConditionMaker>,
    core: Rc<M>,
    /// The ask the `where` is for (type and form: which entry answers decides which leaves it has).
    asked: PageQuery,
}

impl<M: ModuleRead> Sieve<M> {
    /// Take the `where` out of `query` (`None`: it had none) and check it whole: against the leaf makers of the module for
    /// this form, and by building it once.
    ///
    /// # Errors
    /// `bad-arguments` 400: beyond the borders of a `where` ([`within`]).
    /// `unsupported` 501: the form has no filter makers, or its registry claims a combinator (the door owns `all`, `any`,
    /// `one`, `not`). `bad-arguments` 400: a leaf kind the form does not offer, an `about.` argument of the caller, or a
    /// description a maker refuses.
    pub(super) fn open(core: &Rc<M>, query: &mut PageQuery) -> Result<Option<Self>, Refusal> {
        let Some(sent) = &query.filter else {
            return Ok(None);
        };
        // The borders first, for both links: what walks the tree below recurses over it.
        within(sent)?;
        let kinds: Vec<String> = core
            .filters_for(query)
            .map(|leaves| leaves.keys().map(str::to_owned).collect())
            .unwrap_or_default();
        let mut combinators = Registry::<dyn ConditionMaker>::new();
        register_combinators(&mut combinators).map_err(|_| unfilterable())?;
        // A module never brings its own `not`.
        if kinds.iter().any(|kind| combinators.get(kind).is_some()) {
            return Err(unfilterable());
        }
        query.admit_filter(&kinds)?;
        let Some(spec) = query.filter.take() else {
            return Ok(None);
        };
        let sieve = Self {
            spec,
            combinators,
            core: core.clone(),
            asked: query.clone(),
        };
        // Once without facts: an argument a leaf does not take fails the call, also when no record is there to ask about.
        sieve.make(&[]).map_err(|_| not_a_filter())?;
        Ok(Some(sieve))
    }

    fn make(&self, facts: &[Value]) -> Result<Box<dyn Condition>, Refusal> {
        let bound = self.spec.about(facts)?;
        let makers = Over {
            combinators: &self.combinators,
            leaves: self.core.filters_for(&self.asked),
        };
        makers
            .get(bound.kind())
            .ok_or_else(not_a_filter)?
            .make(&bound, &makers)
    }

    /// The fields the `where` names: the text of every leaf argument called `field` or `sort`.
    pub(super) fn fields(&self) -> Vec<&str> {
        let mut named = Vec::new();
        collect(&self.spec, &mut named);
        named
    }

    /// Keep of the CUT `records` those that answer `Yes`. What cannot be built or known is not kept.
    pub(super) async fn sift(&self, records: &mut Vec<RecordView>, at: Utc) {
        let mut kept = Vec::new();
        for record in records.drain(..) {
            let Ok(condition) = self.make(&facts_of(&record)) else {
                continue;
            };
            if condition.fulfilled(&Deaf, at).await == Answer::Yes {
                kept.push(record);
            }
        }
        *records = kept;
    }
}

/// The arguments of a leaf that name a field of the record (a convention of the leaf makers, not the door's to widen).
const FIELD_ARGS: [&str; 2] = ["field", "sort"];

fn collect<'a>(spec: &'a ConditionSpec, into: &mut Vec<&'a str>) {
    let named = spec
        .args
        .iter()
        .filter(|a| FIELD_ARGS.contains(&a.path.as_str()));
    into.extend(named.map(|a| a.text.as_str()));
    spec.parts.iter().for_each(|part| collect(part, into));
}

/// What a leaf is told about a record that was cut already. A path with several values has no ONE value, so it gets no
/// fact (`Open`): taking one of them would let `not` answer `Yes` over a value the leaf never saw.
fn facts_of(record: &RecordView) -> Vec<Value> {
    let once = |path: &str| record.values.iter().filter(|v| v.path == path).count() == 1;
    let shown = record
        .values
        .iter()
        .filter(|v| once(&v.path))
        .map(|v| Value::new(&format!("{ABOUT_VALUE}{}", v.path), &v.text));
    std::iter::once(Value::new(ABOUT_RECORD, &record.id))
        .chain(shown)
        .collect()
}

/// Pattern: Registry - the lookup of ONE build: the combinators of the door first, then the leaves of the module of THIS
/// call. It lives on the stack of the build and is handed down by the combinators.
struct Over<'a> {
    combinators: &'a Registry<dyn ConditionMaker>,
    leaves: Option<&'a Registry<dyn ConditionMaker>>,
}

impl Makers for Over<'_> {
    fn get(&self, kind: &str) -> Option<&dyn ConditionMaker> {
        self.combinators
            .get(kind)
            .or_else(|| self.leaves?.get(kind))
    }
}

/// Pattern: Null Object - the bus of a filter: nothing can be sent or read under anybody's seat.
struct Deaf;

fn nothing<'a, T: 'a>() -> Reply<'a, T> {
    Box::pin(std::future::ready(Err(Refusal::forbidden(
        "a-filter-reads-nothing",
    ))))
}

impl Dispatch for Deaf {
    fn send(&self, _: Command) -> Reply<'_, Applied> {
        nothing()
    }

    fn page<'a>(&'a self, _: &'a KindName, _: PageQuery) -> Reply<'a, Page> {
        nothing()
    }

    fn tree(&self, _: TreeAsk) -> Reply<'_, Node> {
        nothing()
    }
}
