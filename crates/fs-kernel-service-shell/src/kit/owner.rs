//! An owner source that answers a script, and counts how it was asked.
//!
//! Pattern: Test Data Builder + Spy - `n` times `NoMe`, then "me", then whatever comes later; every ask is counted.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use fs_interfaces::owner::fake::person;
use fs_interfaces::owner::{LocalOwner, OwnerProblem};
use fs_types::PersonRef;

/// The "me" of the kit.
const KIT_ME: &str = "urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e71";
/// Another person, for a source that drifts.
const KIT_OTHER: &str = "urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e72";

/// Pattern: Value Object - how many times something happened (asks, asks at once).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AskCount(u32);

impl AskCount {
    /// The count as a number, for a comparison with a limit.
    #[must_use]
    pub fn times(self) -> u32 {
        self.0
    }
}

/// One step of the script.
#[derive(Clone)]
enum Answer {
    Is(Result<PersonRef, OwnerProblem>),
    Panics,
}

#[derive(Default)]
struct Counts {
    asked: AtomicU32,
    now: AtomicU32,
    most: AtomicU32,
}

/// Pattern: Value Object - the hand that opens a [`ScriptedOwner::gated`] source: until it is opened the source says `NoMe`.
#[derive(Clone, Default)]
pub struct Opener(Arc<AtomicBool>);

impl Opener {
    /// From now on the source follows its script.
    pub fn open(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// Pattern: Test Data Builder - a [`LocalOwner`] that follows a script. The LAST step repeats for ever.
#[derive(Clone)]
pub struct ScriptedOwner {
    script: Arc<Vec<Answer>>,
    each: Duration,
    counts: Arc<Counts>,
    /// `Some`: the script starts only when this is opened; before that every ask is `NoMe` and uses no step.
    gate: Option<Opener>,
    /// The next step of the script.
    step: Arc<AtomicU32>,
}

impl ScriptedOwner {
    fn of(script: Vec<Answer>) -> Self {
        Self {
            script: Arc::new(script),
            each: Duration::ZERO,
            counts: Arc::default(),
            gate: None,
            step: Arc::default(),
        }
    }

    /// `NoMe` until the returned [`Opener`] is used, then [`me`](Self::me) (add steps with [`then`](Self::then)): a row decides
    /// WHEN "me" comes.
    #[must_use]
    pub fn gated() -> (Self, Opener) {
        let opener = Opener::default();
        let mut source = Self::of(vec![Answer::Is(Ok(Self::me()))]);
        source.gate = Some(opener.clone());
        (source, opener)
    }

    /// The "me" this kit's sources answer.
    #[must_use]
    pub fn me() -> PersonRef {
        person(KIT_ME)
    }

    /// Another person than [`me`](Self::me).
    #[must_use]
    pub fn another() -> PersonRef {
        person(KIT_OTHER)
    }

    /// The answer `NoMe`.
    #[must_use]
    pub fn no_me() -> OwnerProblem {
        OwnerProblem::NoMe {
            hint: "the kit says: not yet".into(),
        }
    }

    /// `no_me` times `NoMe`, then [`me`](Self::me) for ever.
    #[must_use]
    pub fn me_after(no_me: u32) -> Self {
        let mut script = vec![Answer::Is(Err(Self::no_me())); no_me as usize];
        script.push(Answer::Is(Ok(Self::me())));
        Self::of(script)
    }

    /// Always the same problem, never "me".
    #[must_use]
    pub fn failing(problem: OwnerProblem) -> Self {
        Self::of(vec![Answer::Is(Err(problem))])
    }

    /// A source that panics at every ask.
    #[must_use]
    pub fn panicking() -> Self {
        Self::of(vec![Answer::Panics])
    }

    /// After the steps so far, `later` (and then it repeats).
    #[must_use]
    pub fn then(self, later: Result<PersonRef, OwnerProblem>) -> Self {
        let mut script = (*self.script).clone();
        script.push(Answer::Is(later));
        Self {
            script: Arc::new(script),
            ..self
        }
    }

    /// Every ask takes `each` before it answers.
    #[must_use]
    pub fn slow(self, each: Duration) -> Self {
        Self { each, ..self }
    }

    /// How many times the source was asked.
    #[must_use]
    pub fn asked(&self) -> AskCount {
        AskCount(self.counts.asked.load(Ordering::SeqCst))
    }

    /// The most asks that ran at the same time.
    #[must_use]
    pub fn most_at_once(&self) -> AskCount {
        AskCount(self.counts.most.load(Ordering::SeqCst))
    }
}

/// An ask under way, counted until it ends, also when the source panics.
struct InFlight<'a>(&'a Counts);

impl<'a> InFlight<'a> {
    fn begin(counts: &'a Counts) -> Self {
        counts.asked.fetch_add(1, Ordering::SeqCst);
        let now = counts.now.fetch_add(1, Ordering::SeqCst) + 1;
        counts.most.fetch_max(now, Ordering::SeqCst);
        Self(counts)
    }
}

impl Drop for InFlight<'_> {
    fn drop(&mut self) {
        self.0.now.fetch_sub(1, Ordering::SeqCst);
    }
}

impl LocalOwner for ScriptedOwner {
    fn owner(&self) -> Result<PersonRef, OwnerProblem> {
        let _under_way = InFlight::begin(&self.counts);
        std::thread::sleep(self.each);
        if self
            .gate
            .as_ref()
            .is_some_and(|g| !g.0.load(Ordering::SeqCst))
        {
            return Err(Self::no_me());
        }
        let nth = self.step.fetch_add(1, Ordering::SeqCst) as usize;
        let step = &self.script[nth.min(self.script.len() - 1)];
        match step {
            Answer::Is(answer) => answer.clone(),
            Answer::Panics => panic!("the scripted owner panics on purpose"),
        }
    }
}
