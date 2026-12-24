//! An owner source that answers a script, and counts how it was asked.
//!
//! Pattern: Test Data Builder + Spy - `n` times `NoMe`, then `me`, then what was added with `then`; the last answer repeats.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_interfaces::owner::{LocalOwner, OwnerProblem};
use fs_kernel_types::PersonRef;

/// The id of the "me" a script hands out.
pub const SCRIPTED_ME: &str = "urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e01";

/// Pattern: Value Object - how many asks were counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AskCount(pub u32);

/// One answer of the script: an answer, or a source that panics.
#[derive(Clone)]
enum Step {
    Answer(Result<PersonRef, OwnerProblem>),
    Panic,
}

#[derive(Default)]
struct Counts {
    asked: AtomicU32,
    now: AtomicU32,
    most: AtomicU32,
}

/// Pattern: Test Data Builder + Spy - a clone is the same source (the test keeps one to read the counts).
#[derive(Clone)]
pub struct ScriptedOwner {
    steps: Arc<Mutex<Vec<Step>>>,
    taken: Arc<AtomicU32>,
    each: Duration,
    counts: Arc<Counts>,
    /// `false` while the script is held back: every ask says `NoMe` and the script does not advance.
    open: Arc<AtomicBool>,
}

fn no_me() -> Step {
    Step::Answer(Err(OwnerProblem::NoMe {
        hint: "scripted: no me yet".into(),
    }))
}

impl ScriptedOwner {
    fn of(steps: Vec<Step>) -> Self {
        Self {
            steps: Arc::new(Mutex::new(steps)),
            taken: Arc::default(),
            each: Duration::ZERO,
            counts: Arc::default(),
            open: Arc::new(AtomicBool::new(true)),
        }
    }

    /// "me" for good, but only after [`ScriptedOwner::release`]: until then every ask says `NoMe`, however often the service asks.
    ///
    /// A row that must see the empty door first uses this, not [`ScriptedOwner::me_after`]: a count of asks races with the service's own asks.
    #[must_use]
    pub fn me_when_released() -> Self {
        let owner = Self::of(vec![Step::Answer(Ok(person(SCRIPTED_ME)))]);
        owner.open.store(false, Ordering::SeqCst);
        owner
    }

    /// Lets a held script run (see [`ScriptedOwner::me_when_released`]); a script that was never held is not changed.
    pub fn release(&self) {
        self.open.store(true, Ordering::SeqCst);
    }

    /// `no_me` times `NoMe`, then "me" for good.
    #[must_use]
    pub fn me_after(no_me_times: u32) -> Self {
        let mut steps = vec![no_me(); no_me_times as usize];
        steps.push(Step::Answer(Ok(person(SCRIPTED_ME))));
        Self::of(steps)
    }

    /// The same answer every time (`NoMe`, `Unreachable`, `Invalid` or a "me").
    #[must_use]
    pub fn always(answer: Result<PersonRef, OwnerProblem>) -> Self {
        Self::of(vec![Step::Answer(answer)])
    }

    /// A source that panics at every ask.
    #[must_use]
    pub fn panicking() -> Self {
        Self::of(vec![Step::Panic])
    }

    /// After the steps so far, this answer (and then it repeats).
    ///
    /// # Panics
    /// A thread that asked the source panicked while it held the script (the script is poisoned).
    #[must_use]
    pub fn then(self, later: Result<PersonRef, OwnerProblem>) -> Self {
        self.steps.lock().expect("script").push(Step::Answer(later));
        self
    }

    /// Every ask takes `each` before it answers.
    #[must_use]
    pub fn slow(mut self, each: Duration) -> Self {
        self.each = each;
        self
    }

    /// How many asks started.
    #[must_use]
    pub fn asked(&self) -> AskCount {
        AskCount(self.counts.asked.load(Ordering::SeqCst))
    }

    /// The most asks that were in flight at once.
    #[must_use]
    pub fn most_at_once(&self) -> AskCount {
        AskCount(self.counts.most.load(Ordering::SeqCst))
    }

    /// The other "me" of a drift.
    #[must_use]
    pub fn another_me() -> PersonRef {
        person("urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e02")
    }

    /// The "me" this script hands out.
    #[must_use]
    pub fn me() -> PersonRef {
        person(SCRIPTED_ME)
    }
}

impl LocalOwner for ScriptedOwner {
    fn owner(&self) -> Result<PersonRef, OwnerProblem> {
        self.counts.asked.fetch_add(1, Ordering::SeqCst);
        let now = self.counts.now.fetch_add(1, Ordering::SeqCst) + 1;
        self.counts.most.fetch_max(now, Ordering::SeqCst);
        std::thread::sleep(self.each);
        let step = if self.open.load(Ordering::SeqCst) {
            let steps = self.steps.lock().expect("script");
            let at = self.taken.fetch_add(1, Ordering::SeqCst) as usize;
            steps[at.min(steps.len() - 1)].clone()
        } else {
            no_me()
        };
        self.counts.now.fetch_sub(1, Ordering::SeqCst);
        match step {
            Step::Answer(answer) => answer,
            Step::Panic => panic!("scripted: the owner source panics"),
        }
    }
}
