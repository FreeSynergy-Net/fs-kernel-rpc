//! The steps of a WRITE: the one gate, then the module with or without bytes.
//!
//! Pattern: Template Method as a wrapper - declaration, audience, AI, stamp, profile, rules, what must be seen, then the module; the
//! gate is written once and serves `invoke`, `invokeIf` and `invokeWithBlob`. Deviation: none; split from `steps.rs` (300-line rule).

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_kernel_interfaces::common_capnp::blob;
use fs_kernel_interfaces::module::{Applied, Context, Invocation, ModuleCore, Refusal};
use fs_kernel_interfaces::object::Stamped;

use super::conn_state::Conn;
use super::proofs::Beside;
use super::pull::{BlobLimits, ClientBlob, Limited};
use super::wire::{admit_invocation, bad_arguments};

/// What the gate of a write leaves: the answer of a read word, or the stamp that may go to the module.
pub(super) enum Gate {
    Done(Box<Applied>),
    Go(Box<Cleared>),
}

/// A call that passed every step before the module.
pub(super) struct Cleared {
    stamped: Stamped,
    cx: Context,
}

impl<M: ModuleCore> Conn<M> {
    /// The whole of a write: the gate, then the module.
    pub(super) async fn write_steps(
        &self,
        inv: Invocation,
        level_two: bool,
        beside: Beside,
    ) -> Result<Applied, Refusal> {
        match self.write_gate(inv, level_two, beside, false).await? {
            Gate::Done(applied) => Ok(*applied),
            Gate::Go(go) => self
                .core
                .apply(&go.stamped)
                .await
                .map_err(|r| self.scrub(&go.cx, r, go.stamped.command().what.record.as_deref())),
        }
    }

    /// A write that comes WITH bytes: the SAME gate as [`write_steps`](Self::write_steps) runs first, and the capability of the
    /// caller is wrapped and handed on only after it passed; a refusal returns without touching it.
    pub(super) async fn write_blob_steps(
        &self,
        inv: Invocation,
        beside: Beside,
        source: blob::Client,
        limits: BlobLimits,
    ) -> Result<Applied, Refusal> {
        let Gate::Go(go) = self.write_gate(inv, true, beside, true).await? else {
            return Err(bad_arguments("a read word takes no bytes"));
        };
        let pulled = Limited::new(ClientBlob::new(source, &limits), limits, self.clock.clone());
        self.core
            .apply_with_blob(&go.stamped, &pulled)
            .await
            .map_err(|r| self.scrub(&go.cx, r, go.stamped.command().what.record.as_deref()))
    }

    /// Every step before the module: borders, declaration, audience, AI, stamp, profile, rules, what must be seen. The ONE gate of
    /// a write, with or without bytes (`bytes`: the call carries a blob, so a read word is refused).
    async fn write_gate(
        &self,
        mut inv: Invocation,
        level_two: bool,
        beside: Beside,
        bytes: bool,
    ) -> Result<Gate, Refusal> {
        if !level_two {
            inv.expect = None;
            inv.step = None;
        }
        let Some(seat) = self.seat.as_deref() else {
            return Err(Refusal::forbidden("no-person"));
        };
        // The borders first: nothing of an over-long call is copied, stamped or handed on.
        admit_invocation(&inv)?;
        let cx = seat.context();
        // The declaration first, before profile and rules: unknown key (its text is cut inside `admit`, the one place),
        // then a command for people only sent by a bot or a run.
        let facts = self.core.declared().admit(&inv.command, &cx)?;
        // An AI seat reads and nothing else; after the audience, so a people-only word still says `human-only`.
        seat.reads_only(facts)?;
        // ONE now and ONE stamp per command: kind and activity from the declaration, the arguments of the call, the trail
        // of the seat's run. The profile is asked about THIS stamp and the module is handed the same one.
        let at = self.clock.now();
        let stamped = seat.stamp(facts, inv, at);
        if let Some(word) = &facts.reads {
            if bytes {
                return Err(bad_arguments("a read word takes no bytes"));
            }
            // A read word never reaches `apply`: the read door answers it.
            return self
                .word_steps(seat, word, &stamped, at)
                .await
                .map(|done| Gate::Done(Box::new(done)));
        }
        // A conflict names fields of THIS record, whatever `by` says.
        let record = stamped.command().what.record.as_deref();
        self.ports.clears_stamp(seat, &stamped).await?;
        self.rules_allow(&cx, &stamped.command().what.command, record, at)?;
        // The LAST step before `apply`: a command that was refused above used no proof up.
        self.show(seat, &stamped, &facts.sees, &beside).await?;
        Ok(Gate::Go(Box::new(Cleared { stamped, cx })))
    }
}
