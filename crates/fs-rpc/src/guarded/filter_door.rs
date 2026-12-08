//! The filter in the door: a `where` is asked about the CUT records, it is never handed to a module.
//!
//! Pattern: Registry (the door's own: the combinators of the contract plus one Proxy per leaf maker of the module) +
//! Null Object (the bus that refuses everything). Deviation: none.
//!
//! A leaf learns about a record only what this asker is given: `about.record` and one `about.value.<path>` per shown value.
//! A hidden field has no fact, so the leaf answers `Open`, and only `Yes` keeps a record (`not` does not flip `Open`).
//! `about.kind` is NOT bound: nothing says the kind of a record yet, and the door does not guess it.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use std::rc::Rc;

use fs_interfaces::module::{Applied, ModuleRead, Page, PageQuery, RecordView, Refusal, Value};
use fs_interfaces::object::{
    ABOUT_RECORD, Answer, Command, Condition, ConditionMaker, ConditionSpec, Dispatch, Keyed, Node,
    Registry, Reply, TreeAsk, register_combinators,
};
use fs_types::Utc;

use super::where_wire::within;

/// The prefix of the fact "this shown field of the record".
const ABOUT_VALUE: &str = "about.value.";

/// This form cannot be filtered.
fn unfilterable() -> Refusal {
    Refusal::of("unsupported", 501, "this form cannot be filtered")
}

fn not_a_filter() -> Refusal {
    Refusal::of("bad-arguments", 400, "not a filter of this form")
}

/// Pattern: Specification - the `where` of one call, with the makers that build it.
pub(super) struct Sieve {
    spec: ConditionSpec,
    makers: Registry<dyn ConditionMaker>,
}

impl Sieve {
    /// Take the `where` out of `query` (`None`: it had none) and check it whole: against the leaf makers of the module for
    /// this form, and by building it once.
    ///
    /// # Errors
    /// `bad-arguments` 400: beyond the borders of a `where` ([`within`]).
    /// `unsupported` 501: the form has no filter makers, or its registry claims a combinator (the door owns `all`, `any`,
    /// `one`, `not`). `bad-arguments` 400: a leaf kind the form does not offer, an `about.` argument of the caller, or a
    /// description a maker refuses.
    pub(super) fn open<M: ModuleRead>(
        core: &Rc<M>,
        query: &mut PageQuery,
    ) -> Result<Option<Self>, Refusal> {
        let Some(sent) = &query.filter else {
            return Ok(None);
        };
        // The borders first, for both links: what walks the tree below recurses over it.
        within(sent)?;
        let form: Rc<str> = query.form.as_str().into();
        let kinds: Vec<String> = core
            .filters(&form)
            .map(|leaves| leaves.keys().map(str::to_owned).collect())
            .unwrap_or_default();
        let mut makers = Registry::<dyn ConditionMaker>::new();
        register_combinators(&mut makers).map_err(|_| unfilterable())?;
        for kind in &kinds {
            // A key the combinators hold is refused by the registry: a module never brings its own `not`.
            makers
                .register(Box::new(Leaf {
                    core: core.clone(),
                    form: form.clone(),
                    kind: kind.clone(),
                }))
                .map_err(|_| unfilterable())?;
        }
        query.admit_filter(&kinds)?;
        let Some(spec) = query.filter.take() else {
            return Ok(None);
        };
        let sieve = Self { spec, makers };
        // Once without facts: an argument a leaf does not take fails the call, also when no record is there to ask about.
        sieve.make(&[]).map_err(|_| not_a_filter())?;
        Ok(Some(sieve))
    }

    fn make(&self, facts: &[Value]) -> Result<Box<dyn Condition>, Refusal> {
        let bound = self.spec.about(facts)?;
        self.makers
            .get(&bound.kind)
            .ok_or_else(not_a_filter)?
            .make(&bound, &self.makers)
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

/// Pattern: Proxy - one leaf maker of the module under its own key in the door's registry.
struct Leaf<M> {
    core: Rc<M>,
    form: Rc<str>,
    kind: String,
}

impl<M> Keyed for Leaf<M> {
    fn key(&self) -> &str {
        &self.kind
    }
}

impl<M: ModuleRead> ConditionMaker for Leaf<M> {
    fn make(
        &self,
        spec: &ConditionSpec,
        makers: &Registry<dyn ConditionMaker>,
    ) -> Result<Box<dyn Condition>, Refusal> {
        self.core
            .filters(&self.form)
            .and_then(|leaves| leaves.get(&self.kind))
            .ok_or_else(not_a_filter)?
            .make(spec, makers)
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

    fn page<'a>(&'a self, _: &'a str, _: PageQuery) -> Reply<'a, Page> {
        nothing()
    }

    fn tree(&self, _: TreeAsk) -> Reply<'_, Node> {
        nothing()
    }
}
