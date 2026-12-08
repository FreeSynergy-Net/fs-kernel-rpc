//! Where a refusal LEAVES the door for a caller of a connection, wire or linked link.
//!
//! Pattern: Decorator over the steps of a call (`steps.rs`, `proofs/door.rs`) - every refusal goes through
//! [`Refusal::or_internal`] HERE, so a half-filled one of a module or a port never reaches a caller. Deviation: methods
//! of the same type, not a second object. The two exits of the ports stand at the ports (`seat.rs`, `run.rs`).

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_interfaces::module::{
    Applied, Blob, ChangePage, ChangesQuery, Context, Follow, Invocation, ModuleCore, Page,
    PageQuery, Refusal, StepRef,
};
use fs_interfaces::object::{Proof, ProofAsk};

use super::conn::Conn;
use super::proofs::{Beside, Proofs};

impl<M: ModuleCore> Conn<M> {
    pub(super) async fn write(
        &self,
        inv: Invocation,
        level_two: bool,
        beside: Beside,
    ) -> Result<Applied, Refusal> {
        let out = self.write_steps(inv, level_two, beside).await;
        out.map_err(Refusal::or_internal)
    }

    pub(super) async fn read_page(&self, query: PageQuery) -> Result<Page, Refusal> {
        self.page_steps(query).await.map_err(Refusal::or_internal)
    }

    pub(super) async fn read_blob(&self, record: &str, field: &str) -> Result<Blob, Refusal> {
        let out = self.blob_steps(record, field).await;
        out.map_err(Refusal::or_internal)
    }

    pub(super) async fn revert(&self, change: &str, step: StepRef) -> Result<Applied, Refusal> {
        let out = self.revert_steps(change, step).await;
        out.map_err(Refusal::or_internal)
    }

    pub(super) async fn changes(&self, query: ChangesQuery) -> Result<ChangePage, Refusal> {
        self.changes_steps(query)
            .await
            .map_err(Refusal::or_internal)
    }

    /// What a `watch` of `form` and `scope` follows.
    pub(super) async fn follow(
        &self,
        cx: &Context,
        form: &str,
        scope: &str,
    ) -> Result<Follow, Refusal> {
        let out = self.follow_steps(cx, form, scope).await;
        out.map_err(Refusal::or_internal)
    }

    pub(super) async fn prove(&self, proofs: &Proofs, ask: ProofAsk) -> Result<Proof, Refusal> {
        let out = self.prove_steps(proofs, ask).await;
        out.map_err(Refusal::or_internal)
    }
}
