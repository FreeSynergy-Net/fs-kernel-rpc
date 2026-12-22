//! Asking the conditions of a permit.
//!
//! Pattern: Factory Method in a Registry (the makers of the contract) behind a Decorator ([`Strict`]) that every maker passes
//! when it is registered here: it refuses an argument name the maker did not declare. Deviation: none.
//!
//! Whatever cannot be answered - no maker, a description a maker refuses, a stored description that says what it is about -
//! is `Open`, and `Open` counts as `No`.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_kernel_interfaces::module::{Refusal, Value};
use fs_kernel_interfaces::object::{
    Answer, Bound, Condition, ConditionMaker, ConditionSpec, Dispatch, Keyed, Makers, Refused,
    Registry,
};
use fs_kernel_types::Utc;

/// The fact "which run is asking".
pub const ABOUT_RUN: &str = "about.run";
/// The fact "which person the run works for".
pub const ABOUT_SENDER: &str = "about.sender";

/// Pattern: Registry + Port - the makers of this program and the link its conditions read through.
///
/// Rules for a maker: WHO is meant is read only from the facts ([`Bound::facts`]), never from an argument of its own; its own
/// argument names are declared at [`with`](Self::with). The link `bus` is the program's own, never a seat of the run asked about.
pub struct Conditions {
    makers: Registry<dyn ConditionMaker>,
    bus: Box<dyn Dispatch>,
}

impl Conditions {
    /// No makers yet: every condition is `Open`.
    #[must_use]
    pub fn new(bus: impl Dispatch + 'static) -> Self {
        Self {
            makers: Registry::new(),
            bus: Box::new(bus),
        }
    }

    /// With `maker`, whose descriptions may carry the arguments `args` (and the facts `about.run`, `about.sender`).
    ///
    /// # Errors
    /// The key is empty or taken.
    pub fn with(
        mut self,
        maker: impl ConditionMaker + 'static,
        args: &'static [&'static str],
    ) -> Result<Self, Refused> {
        self.makers.register(Box::new(Strict {
            inner: Box::new(maker),
            args,
        }))?;
        Ok(self)
    }

    /// One answer per description of `specs`, which come from the store: each goes through
    /// [`ConditionSpec::about`] before it is made. One beyond the borders of the contract
    /// ([`ConditionSpec::within_borders`]) is never built (`Open`): `about` and the makers walk it without a bound.
    pub(super) async fn ask(
        &self,
        specs: &[ConditionSpec],
        facts: &[Value],
        at: Utc,
    ) -> Vec<Answer> {
        let mut out = Vec::with_capacity(specs.len());
        for spec in specs {
            let made = spec
                .within_borders()
                .then(|| spec.about(facts).and_then(|bound| self.make(&bound)));
            out.push(match made {
                Some(Ok(condition)) => condition.fulfilled(self.bus.as_ref(), at).await,
                _ => Answer::Open,
            });
        }
        out
    }

    fn make(&self, bound: &Bound) -> Result<Box<dyn Condition>, Refusal> {
        let maker = self
            .makers
            .get(bound.kind())
            .ok_or_else(|| Refusal::forbidden("unknown-kind"))?;
        maker.make(bound, &self.makers)
    }
}

/// Pattern: Decorator - refuses an argument the maker did not declare, before the maker sees the description.
struct Strict {
    inner: Box<dyn ConditionMaker>,
    args: &'static [&'static str],
}

impl Keyed for Strict {
    fn key(&self) -> &str {
        self.inner.key()
    }
}

impl ConditionMaker for Strict {
    fn make(&self, bound: &Bound, makers: &dyn Makers) -> Result<Box<dyn Condition>, Refusal> {
        // A stored argument never carries an `about.` name (`ConditionSpec::about` refuses it): the facts come apart.
        if !bound
            .args()
            .iter()
            .all(|a| self.args.contains(&a.path.as_str()))
        {
            return Err(Refusal::forbidden("unknown-argument"));
        }
        self.inner.make(bound, makers)
    }
}
