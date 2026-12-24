//! Step (2b) for a wrapper's OWN words and for the door of a module's own contract: the declared command, then the profile.
//!
//! Pattern: Template Method step (the order of `steps.rs`: admit, stamp, then the profile of the seat). Deviation: none; split
//! from `seat.rs` (300-line rule).

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_kernel_interfaces::module::kinds;
use fs_kernel_interfaces::module::{Declaration, Invocation, Refusal};
use fs_kernel_types::Utc;

use super::WATCH_COMMAND;
use super::exits::leaving;
use super::own_words::own_words;
use super::ports::Ports;
use super::seat::Seat;

impl Ports {
    /// Step (2b) for one of the wrapper's OWN words on `seat`: `form.read`, `change.watch`, `change.revert`, `run.start`.
    /// A key of a module is asked with [`clears_declared`](Self::clears_declared).
    ///
    /// # Errors
    /// `unknown-command` 404: not a word of the wrapper; `forbidden`: outside the profile, or `run-seat` (a run gets no
    /// `change.watch`, whatever its profile lists).
    pub async fn clears(&self, seat: &Seat, command: &str, at: Utc) -> Result<(), Refusal> {
        self.clears_declared(seat, own_words(), command, at).await
    }

    /// Step (2b) for the door of a module's OWN contract: `command` is the capability key the module's `commands.json` gives
    /// that call, `declared` the module's declaration ([`ModuleRead::declared`](fs_kernel_interfaces::module::ModuleRead::declared)).
    /// A contract method without a declared command is not served, and none with a `sees` parameter: this step gets no
    /// arguments and no proofs, so it can show nothing.
    ///
    /// # Errors
    /// `unknown-command` 404: not declared; `unsupported` 501: the command declares a `sees` parameter;
    /// `forbidden`: `human-only`, outside the profile, or `run-seat` (`change.watch` on a seat of a run).
    pub async fn clears_declared(
        &self,
        seat: &Seat,
        declared: &Declaration,
        command: &str,
        at: Utc,
    ) -> Result<(), Refusal> {
        let out = self.declared_steps(seat, declared, command, at, true).await;
        out.map_err(leaving)
    }

    /// The spend-free sibling of [`clears`](Self::clears): the same refusals, NOTHING charged. The answer is ADVISORY only: a
    /// "yes" carries no clearance and the door's own step re-checks everything when the command is really made, so the
    /// profile may narrow between the two.
    ///
    /// # Errors
    /// As [`clears`](Self::clears).
    pub async fn may(&self, seat: &Seat, command: &str, at: Utc) -> Result<(), Refusal> {
        self.may_declared(seat, own_words(), command, at).await
    }

    /// The spend-free sibling of [`clears_declared`](Self::clears_declared) (advisory, nothing charged; see [`may`](Self::may)).
    ///
    /// # Errors
    /// As [`clears_declared`](Self::clears_declared).
    pub async fn may_declared(
        &self,
        seat: &Seat,
        declared: &Declaration,
        command: &str,
        at: Utc,
    ) -> Result<(), Refusal> {
        let out = self
            .declared_steps(seat, declared, command, at, false)
            .await;
        out.map_err(leaving)
    }

    async fn declared_steps(
        &self,
        seat: &Seat,
        declared: &Declaration,
        command: &str,
        at: Utc,
        spend: bool,
    ) -> Result<(), Refusal> {
        let facts = declared.admit(command, &seat.context())?;
        seat.reads_only(facts)?;
        if !facts.sees.is_empty() {
            return Err(Refusal::saying(&kinds::UNSUPPORTED, "sees"));
        }
        let mut what = Invocation::default();
        command.clone_into(&mut what.command);
        let stamped = seat.stamp(facts, what, at);
        // Version 1 (S-1): a run watches nothing. A pushed change is counted against no budget and reads no permit again,
        // so a spent or narrowed run would go on hearing. Refused before a step is charged, as the proof door refuses a run.
        if command == WATCH_COMMAND && seat.run().is_some() {
            return Err(Refusal::forbidden("run-seat"));
        }
        self.clears_stamp_as(seat, &stamped, spend).await
    }
}
