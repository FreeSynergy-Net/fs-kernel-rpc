//! Where a refusal LEAVES the door for a caller of a connection, wire or linked link.
//!
//! Pattern: Decorator over the steps of a call (`steps.rs`, `proofs/door.rs`) - every refusal goes through [`leaving`]
//! HERE, so an unbounded detail of a module or a port never reaches a caller. Deviation: methods
//! of the same type, not a second object. The two exits of the ports (`seat.rs`, `run.rs`) call the same function.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_kernel_interfaces::common_capnp::blob;
use fs_kernel_interfaces::module::kinds;
use fs_kernel_interfaces::module::{
    Applied, Blob, ChangePage, ChangesQuery, Context, Follow, Invocation, ModuleCore, Page,
    PageQuery, Refusal, StepRef,
};
use fs_kernel_interfaces::object::{Keyed as _, Node, Proof, ProofAsk, TreeAsk};

use super::conn_state::Conn;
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

/// The ONE exit of a refusal. The contract's [`Refusal`] is checked where it is made (a broken word, a status that is no
/// refusal and every 500 become `internal` 500 with nothing of what they carried), so only the detail of any other is
/// made [`readable`] here, and a server-side one (500 and up) keeps its word and status only.
#[allow(clippy::needless_pass_by_value)] // used as `map_err(leaving)`
pub(super) fn leaving(refusal: Refusal) -> Refusal {
    let status = refusal.status().code();
    // A server-side refusal speaks about the inside of a service, not about the call: its word and status only.
    let detail = if status >= SERVER_SIDE {
        String::new()
    } else {
        readable(refusal.detail())
    };
    Refusal::from_wire(
        refusal.kind().key(),
        status,
        &detail,
        refusal.clash().cloned(),
    )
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

    /// A write WITH bytes: a door that was given no limits takes none (`unsupported`, nothing read, nothing stamped).
    pub(super) async fn write_with_blob(
        &self,
        inv: Invocation,
        source: blob::Client,
        beside: Beside,
    ) -> Result<Applied, Refusal> {
        let Some(limits) = self.blob_limits else {
            return Err(leaving(Refusal::saying(&kinds::UNSUPPORTED, "")));
        };
        let out = self.write_blob_steps(inv, beside, source, limits).await;
        out.map_err(leaving)
    }

    pub(super) async fn read_page(&self, query: PageQuery) -> Result<Page, Refusal> {
        self.page_steps(query).await.map_err(leaving)
    }

    /// An AI seat reaches the module only through a declared read word: the raw reads (`tree`, `blob`, `changes`, `revert`,
    /// `watch`) are refused for it, `ai-read-only`.
    pub(super) fn not_ai(&self) -> Result<(), Refusal> {
        match self.seat.as_deref() {
            Some(seat) if seat.ai().is_some() => Err(Refusal::forbidden("ai-read-only")),
            _ => Ok(()),
        }
    }

    pub(super) async fn read_tree(&self, ask: TreeAsk) -> Result<Node, Refusal> {
        self.not_ai().map_err(leaving)?;
        self.tree_steps(ask).await.map_err(leaving)
    }

    pub(super) async fn read_blob(&self, record: &str, field: &str) -> Result<Blob, Refusal> {
        self.not_ai().map_err(leaving)?;
        let out = self.blob_steps(record, field).await;
        out.map_err(leaving)
    }

    pub(super) async fn revert(&self, change: &str, step: StepRef) -> Result<Applied, Refusal> {
        self.not_ai().map_err(leaving)?;
        let out = self.revert_steps(change, step).await;
        out.map_err(leaving)
    }

    pub(super) async fn changes(&self, query: ChangesQuery) -> Result<ChangePage, Refusal> {
        self.not_ai().map_err(leaving)?;
        self.changes_steps(query).await.map_err(leaving)
    }

    /// What a `watch` of `form` and `scope` follows.
    pub(super) async fn follow(
        &self,
        cx: &Context,
        form: &str,
        scope: &str,
    ) -> Result<Follow, Refusal> {
        if let Err(no) = self.not_ai() {
            return Err(leaving(no));
        }
        let out = self.follow_steps(cx, form, scope).await;
        out.map_err(leaving)
    }

    pub(super) async fn prove(&self, proofs: &Proofs, ask: ProofAsk) -> Result<Proof, Refusal> {
        let out = self.prove_steps(proofs, ask).await;
        out.map_err(leaving)
    }
}
