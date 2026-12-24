//! A run, as the receiving end holds it: its profile, the runs above it, what it used.
//!
//! Pattern: Chain of Responsibility (the lineage of a run) - a run started by a run is limited by ITS profile AND by every
//! profile above it (`own.meet(asked)`), and every step is charged to it AND to every run above it, so starting children never
//! adds budget. The permits are read again at every step: a profile a person narrows narrows the running runs too.
//! Deviation: the chain does not hand a request on; every link must say yes.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

use fs_kernel_interfaces::module::{Actor, Initiator, Refusal, RunMark, START_COMMAND};
use fs_kernel_interfaces::object::{
    DEPTH, Frame, ObjectRef, Permit, Permits, ProfileRef, SECONDS, STEPS, Trail, Used,
};
use fs_kernel_types::{CheckedName as _, KindName, PersonRef, Utc};

use super::exits::leaving;
use super::ports::Ports;
use super::reserved::Reserved;
use super::seat::Seat;

/// The kind the run mark names a run by (the shape of the contract: a run is an object of this kind).
const RUN_KIND: &str = "Run";

/// Pattern: Entity - one run. Made only by [`Ports::start_run`]; there is no way to change its profile or to reset what it used.
/// One `Rc<Run>` shared by several connections (or several doors of one program) is ONE budget.
pub struct Run {
    id: String,
    person: PersonRef,
    initiator: Initiator,
    profile: ProfileRef,
    parent: Option<Rc<Run>>,
    trail: Trail,
    started: Instant,
    used: RefCell<Used>,
    /// Set once by [`Run::end`]; never unset.
    ended: Cell<bool>,
}

impl Run {
    fn new(
        id: String,
        (person, initiator): (PersonRef, Initiator),
        profile: ProfileRef,
        parent: Option<Rc<Run>>,
        trail: Trail,
    ) -> Rc<Self> {
        Rc::new(Self {
            id,
            person,
            initiator,
            profile,
            parent,
            trail,
            started: Instant::now(),
            used: RefCell::new(Used::default()),
            ended: Cell::new(false),
        })
    }

    /// A first run of a lineage started by `who`, for the rows that need a chain the door cannot start today (a first run
    /// of an AI seat is refused, so only a test can stand for it).
    #[cfg(test)]
    pub(super) fn first_for_test(who: (PersonRef, Initiator), profile: ProfileRef) -> Rc<Self> {
        Self::new(
            "test-run".to_owned(),
            who,
            profile,
            None,
            Trail::from_frames(Vec::new()),
        )
    }

    /// The name of this run, given by the receiving end: what the conditions are asked about (`about.run`).
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The profile this run was started with. What it may do is the overlap with every profile above it.
    #[must_use]
    pub fn profile(&self) -> &ProfileRef {
        &self.profile
    }

    /// The person the run works for: whoever started the first run of the lineage.
    #[must_use]
    pub fn person(&self) -> &PersonRef {
        &self.person
    }

    /// Who started the lineage of this run: copied from the parent for every child, set once by the door at the first run
    /// (from the stamp of the seat that started it), never from an argument, the frame or the wire.
    #[must_use]
    pub fn initiator(&self) -> Initiator {
        self.initiator
    }

    /// The workflows of this run and of the runs above it, held here and not taken from a command.
    #[must_use]
    pub fn trail(&self) -> &Trail {
        &self.trail
    }

    /// End this run for good: every NEW link or connection of it, and every new call on one that is open, is refused from now on
    /// (`forbidden` `run-ended`, before a step is charged). Interior state, so whoever holds the `Rc<Run>` can end it; nothing
    /// brings a run back, and a child of an ended run is ended with it.
    pub fn end(&self) {
        self.ended.set(true);
    }

    /// Whether this run, or a run above it, was ended.
    #[must_use]
    pub fn is_ended(&self) -> bool {
        self.lineage().iter().any(|run| run.ended.get())
    }

    /// The mark the door stamps on every context of this run: which run, started by whom. `None` only if the kind name does not
    /// parse (never today): the seat is then refused, fail closed.
    pub(super) fn mark(&self) -> Option<RunMark> {
        let kind = KindName::parse(RUN_KIND).ok()?;
        Some(RunMark::new(
            ObjectRef::new(kind, &self.id),
            self.person.clone(),
        ))
    }

    /// This run and the runs above it, the first one first.
    fn lineage(&self) -> Vec<&Run> {
        let mut out = vec![self];
        while let Some(parent) = out[out.len() - 1].parent.as_deref() {
            out.push(parent);
        }
        out.reverse();
        out
    }

    /// The effective permit of every run of the lineage, the first one first; the last one is this run's.
    pub(super) async fn permits(&self, store: &dyn Permits) -> Result<Vec<Permit>, Refusal> {
        let mut out: Vec<Permit> = Vec::new();
        for run in self.lineage() {
            let own = store.permit(&run.profile).await?;
            let effective = out.last().map_or_else(|| own.clone(), |up| up.meet(&own));
            out.push(effective);
        }
        Ok(out)
    }

    /// Charge ONE step to every run of the lineage and say what each one has used now; no `await` in here, so two commands
    /// cannot both pass at limit - 1. A refused command keeps its step: probing costs budget.
    /// Seconds are ALWAYS counted: an unlisted counter has the limit 0, so a profile that lets a run live lists its seconds.
    ///
    /// # Errors
    /// A run ABOVE this one has no budget left.
    pub(super) fn charge(&self, permits: &[Permit]) -> Result<Used, Refusal> {
        self.used_after_step(permits, true)
    }

    /// What [`charge`](Self::charge) would answer, with NOTHING counted: the same refusals, no step spent, so a question that
    /// creates no run (`may_run`) never spends the budget of an almost-spent run.
    ///
    /// # Errors
    /// A run ABOVE this one has no budget left.
    pub(super) fn peek(&self, permits: &[Permit]) -> Result<Used, Refusal> {
        self.used_after_step(permits, false)
    }

    fn used_after_step(&self, permits: &[Permit], spend: bool) -> Result<Used, Refusal> {
        let mut own = Used::default();
        let mut above_spent = false;
        let lineage = self.lineage();
        for (run, permit) in lineage.iter().zip(permits) {
            let mut used = if spend {
                run.used.borrow_mut().count(STEPS, 1);
                run.used.borrow().clone()
            } else {
                let mut seen = run.used.borrow().clone();
                seen.count(STEPS, 1);
                seen
            };
            used.count(SECONDS, run.started.elapsed().as_secs());
            if std::ptr::eq(*run, self) {
                own = used;
            } else if !permit.budget().covers(&used) {
                above_spent = true;
            }
        }
        if above_spent {
            return Err(Refusal::forbidden("budget-of-a-run-above"));
        }
        Ok(own)
    }
}

impl Ports {
    /// `run.start`: a run under `asked`, started by the seat `by`.
    ///
    /// * A person outside a run starts a first run. A profile that is unknown then clears nothing.
    /// * A run starts a child only if ITS permit lists [`START_COMMAND`] (one step, conditions asked). The child gets
    ///   `own.meet(asked)`, and the depth of the overlap is the limit handed to [`Trail::enter`].
    /// * A bot without a run starts nothing (the empty permit).
    ///
    /// # Errors
    /// `forbidden`: as above, or `asked` of a child is unknown; `loop` 508: same call, or too deep.
    pub async fn start_run(
        &self,
        by: &Seat,
        asked: ProfileRef,
        frame: Frame,
        at: Utc,
    ) -> Result<Rc<Run>, Refusal> {
        let out = self.start_steps(by, asked, frame, at).await;
        out.map_err(leaving)
    }

    async fn start_steps(
        &self,
        by: &Seat,
        asked: ProfileRef,
        frame: Frame,
        at: Utc,
    ) -> Result<Rc<Run>, Refusal> {
        Reserved::refuse_run(&asked)?;
        let cx = by.context();
        let Some(parent) = by.run() else {
            if cx.actor() != Actor::Person {
                return Err(Refusal::forbidden("no-profile"));
            }
            let trail = Trail::from_frames(vec![frame]);
            let id = self.run_ids.next_id();
            let who = (cx.person().clone(), cx.initiator());
            return Ok(Run::new(id, who, asked, None, trail));
        };
        self.clears(by, START_COMMAND, at).await?;
        let own = parent.permits(self.permits.as_ref()).await?;
        let child = self.permits.permit(&asked).await?;
        let Some(own) = own.last() else {
            return Err(Refusal::forbidden("no-profile"));
        };
        let depth = own.meet(&child).budget().limit(DEPTH);
        let trail = parent
            .trail
            .enter(frame, usize::try_from(depth).unwrap_or(usize::MAX))?;
        Ok(Run::new(
            self.run_ids.next_id(),
            (cx.person().clone(), parent.initiator()),
            asked,
            Some(parent.clone()),
            trail,
        ))
    }
}
