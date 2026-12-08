//! Where a refusal LEAVES the door for a caller of a connection, wire or linked link.
//!
//! Pattern: Decorator over the steps of a call (`steps.rs`, `proofs/door.rs`) - every refusal goes through [`leaving`]
//! HERE, so a half-filled or unbounded one of a module or a port never reaches a caller. Deviation: methods
//! of the same type, not a second object. The two exits of the ports (`seat.rs`, `run.rs`) call the same function.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_interfaces::module::{
    Applied, Blob, ChangePage, ChangesQuery, Context, Follow, Invocation, ModuleCore, Page,
    PageQuery, Refusal, StepRef,
};
use fs_interfaces::object::{Node, Proof, ProofAsk, TreeAsk};

use super::conn::Conn;
use super::proofs::{Beside, Proofs};

/// The most bytes of the `detail` of a refusal (a rule's reason is one) that leave the door: a code or a short text.
const DETAIL_MAX: usize = 512;

/// What a text for people does not hold: control characters, line and paragraph separators, direction overrides.
fn unprintable(c: char) -> bool {
    c.is_control() || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// The first status of the server side: from here on a refusal speaks about the inside of a service, not about the call.
const SERVER_SIDE: u16 = 500;

/// A text of a module or a port without unprintable characters (each becomes a space), cut to [`DETAIL_MAX`] at a
/// character.
fn readable(text: &str) -> String {
    let mut end = text.len().min(DETAIL_MAX);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].replace(unprintable, " ")
}

/// The ONE exit of a refusal: [`Refusal::or_internal`]; a server-side one keeps its word and status ONLY - its detail
/// goes to the log of the service and its conflict is dropped; the detail of any other is made [`readable`].
pub(super) fn leaving(refusal: Refusal) -> Refusal {
    let mut refusal = refusal.or_internal();
    if refusal.status >= SERVER_SIDE {
        if !refusal.detail.is_empty() {
            let (kind, detail) = (readable(&refusal.kind), readable(&refusal.detail));
            eprintln!("fs-rpc door: {} {kind}: {detail}", refusal.status);
        }
        return Refusal::of(&refusal.kind, refusal.status, "");
    }
    refusal.detail = readable(&refusal.detail);
    refusal
}

impl<M: ModuleCore> Conn<M> {
    pub(super) async fn write(
        &self,
        inv: Invocation,
        level_two: bool,
        beside: Beside,
    ) -> Result<Applied, Refusal> {
        let out = self.write_steps(inv, level_two, beside).await;
        out.map_err(leaving)
    }

    pub(super) async fn read_page(&self, query: PageQuery) -> Result<Page, Refusal> {
        self.page_steps(query).await.map_err(leaving)
    }

    pub(super) async fn read_tree(&self, ask: TreeAsk) -> Result<Node, Refusal> {
        self.tree_steps(ask).await.map_err(leaving)
    }

    pub(super) async fn read_blob(&self, record: &str, field: &str) -> Result<Blob, Refusal> {
        let out = self.blob_steps(record, field).await;
        out.map_err(leaving)
    }

    pub(super) async fn revert(&self, change: &str, step: StepRef) -> Result<Applied, Refusal> {
        let out = self.revert_steps(change, step).await;
        out.map_err(leaving)
    }

    pub(super) async fn changes(&self, query: ChangesQuery) -> Result<ChangePage, Refusal> {
        self.changes_steps(query).await.map_err(leaving)
    }

    /// What a `watch` of `form` and `scope` follows.
    pub(super) async fn follow(
        &self,
        cx: &Context,
        form: &str,
        scope: &str,
    ) -> Result<Follow, Refusal> {
        let out = self.follow_steps(cx, form, scope).await;
        out.map_err(leaving)
    }

    pub(super) async fn prove(&self, proofs: &Proofs, ask: ProofAsk) -> Result<Proof, Refusal> {
        let out = self.prove_steps(proofs, ask).await;
        out.map_err(leaving)
    }
}
