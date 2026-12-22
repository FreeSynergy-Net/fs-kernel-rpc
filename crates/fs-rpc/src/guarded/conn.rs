//! One connection of a guarded module: its `Context` and the `FormSource` server for it.
//!
//! Pattern: Template Method as a wrapper - the order parse -> check the rules -> change -> answer is written once here.
//! Deviation: none; the module never sees a step it could leave out, and the context never comes from a call argument.

#![allow(clippy::field_reassign_with_default)] // the values are `#[non_exhaustive]`: built by Default plus assignment
#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value
#![allow(clippy::unused_async_trait_impl)] // the generated server trait is async; some methods have nothing to await

use crate::own_kinds;
use std::rc::Rc;

use fs_kernel_interfaces::formsource_capnp::form_source::{
    BlobParams, BlobResults, ChangesParams, ChangesResults, HelloParams, HelloResults,
    IntroduceParams, IntroduceResults, InvokeIfParams, InvokeIfResults, InvokeParams,
    InvokeResults, InvokeWithBlobParams, InvokeWithBlobResults, NarrowToAiParams,
    NarrowToAiResults, PageParams, PageResults, RevertParams, RevertResults, Server, TreeParams,
    TreeResults, WatchParams, WatchResults,
};
use fs_kernel_interfaces::module::{
    ChangesQuery, Claimed, ModuleCore, PageQuery, Refusal, RevisionToken,
};

use super::blob::Bytes;
use super::exits::leaving;
use super::proofs::{Beside, RecordForms};
use super::pull::BlobLimits;
use super::read_words::ReadKinds;
use super::seat::Seat;
use super::tree_cursors::TreeCursors;
use super::tree_wire::{read_tree_ask, write_node};
use super::where_wire::read_where;
use super::wire::{
    NAME, problem_of, refusal_error, weight, write_applied, write_change_ref, write_conflict,
    write_cursor, write_page,
};
use super::wire_read::{cursor_text, invocation, name, read_change_id, read_step, source_type};
use super::{Ports, WatchHub};
use std::sync::Arc;

use crate::page::check_answer;
use crate::problem::invalid_request;
use fs_types::Clock;

pub(super) struct Conn<M: ModuleCore> {
    pub(super) core: Rc<M>,
    pub(super) hub: Rc<WatchHub>,
    pub(super) clock: Arc<dyn Clock>,
    /// The seat of this connection, dropped with it. `None`: the connection has no known person; everything is refused
    /// (fail closed).
    pub(super) seat: Option<Rc<Seat>>,
    /// The ports (the permits of profiles and the conditions are asked through them).
    pub(super) ports: Rc<Ports>,
    /// The record forms of the module: its own read door for a `sees` parameter of an own kind. NOT the proof table.
    pub(super) forms: RecordForms,
    /// The places of the cursors of `tree`: ONE store for all links of the module.
    pub(super) cursors: Rc<TreeCursors>,
    /// The kinds whose read words the door answers, with their forms.
    pub(super) reads: ReadKinds,
    /// What one `invokeWithBlob` may pull; `None`: this door takes no bytes (refused `unsupported` before anything is read).
    pub(super) blob_limits: Option<BlobLimits>,
}

/// An answer of a write: `failed` + `problem`; a refusal leaves `result` empty.
macro_rules! answer {
    ($results:expr, $outcome:expr) => {{
        let mut out = $results.get();
        match $outcome {
            Ok(applied) => {
                out.set_failed(false);
                write_applied(out.init_result(), applied)?;
            }
            Err(refusal) => {
                out.set_failed(true);
                problem_of(refusal).write(out.init_problem());
            }
        }
    }};
}

impl<M: ModuleCore> Server for Conn<M> {
    async fn hello(
        self: Rc<Self>,
        _: HelloParams,
        mut results: HelloResults,
    ) -> Result<(), capnp::Error> {
        let mut out = results.get();
        out.set_level(self.core.level());
        out.set_provider(self.core.provider());
        Ok(())
    }

    async fn page(
        self: Rc<Self>,
        params: PageParams,
        mut results: PageResults,
    ) -> Result<(), capnp::Error> {
        let p = params.get()?;
        let mut query = PageQuery::default();
        query.form = name(p.get_form()?)?;
        query.scope = name(p.get_scope()?)?;
        query.cursor = cursor_text(p.get_cursor()?)?;
        query.limit = p.get_limit();
        query.source_type = source_type(p.get_type()?)?;
        if p.has_where() {
            // Read whole or refused whole; `read_page` applies it itself, the module never gets it.
            query.filter = Some(read_where(p.get_where()?).map_err(|r| refusal_error(&r))?);
        }
        // An AI seat's `page` is cleared by the read word of the form's KIND (`ai_page.rs`), never by `form.read`; then the rules, the hidden fields and the secret floor strike.
        let page = self.read_page(query).await.map_err(|r| refusal_error(&r))?;
        check_answer(weight(&page))?;
        let mut out = results.get();
        write_page(out.reborrow().init_page(), &page);
        // The echo of the type that answered; empty = this module did not read `type` (the asker decides what that means).
        out.set_type(page.answered.as_str());
        write_cursor(out.init_next(), &page.next);
        Ok(())
    }

    async fn tree(
        self: Rc<Self>,
        params: TreeParams,
        mut results: TreeResults,
    ) -> Result<(), capnp::Error> {
        let ask = read_tree_ask(params.get()?.get_ask()?).map_err(|r| refusal_error(&r))?;
        let node = self.read_tree(ask).await.map_err(|r| refusal_error(&r))?;
        write_node(results.get().init_root(), &node);
        Ok(())
    }

    async fn narrow_to_ai(
        self: Rc<Self>,
        params: NarrowToAiParams,
        mut results: NarrowToAiResults,
    ) -> Result<(), capnp::Error> {
        let narrowed = self
            .narrowed(name(params.get()?.get_name()?)?.as_str())
            .await
            .map_err(|r| refusal_error(&r))?;
        results.get().set_client(capnp_rpc::new_client(narrowed));
        Ok(())
    }

    async fn blob(
        self: Rc<Self>,
        params: BlobParams,
        mut results: BlobResults,
    ) -> Result<(), capnp::Error> {
        let p = params.get()?;
        let (record, field) = (name(p.get_record()?)?, name(p.get_field()?)?);
        let blob = self
            .read_blob(&record, &field)
            .await
            .map_err(|r| refusal_error(&r))?;
        results
            .get()
            .set_blob(capnp_rpc::new_client(Bytes::new(blob)));
        Ok(())
    }

    async fn invoke(
        self: Rc<Self>,
        params: InvokeParams,
        mut results: InvokeResults,
    ) -> Result<(), capnp::Error> {
        let p = params.get()?;
        let inv = invocation(p.get_command()?, p.get_record()?, p.get_args()?)?;
        let outcome = self.write(inv, false, Beside::nothing()).await;
        answer!(results, &outcome);
        Ok(())
    }

    async fn invoke_if(
        self: Rc<Self>,
        params: InvokeIfParams,
        mut results: InvokeIfResults,
    ) -> Result<(), capnp::Error> {
        let p = params.get()?;
        let mut inv = invocation(p.get_command()?, p.get_record()?, p.get_args()?)?;
        inv.expect = RevisionToken::from_wire_text(&name(p.get_expect()?)?);
        let step = read_step(p.get_step()?)?;
        inv.step = (!(step.run.is_empty() && step.step.is_empty())).then_some(step);
        let outcome = self.write(inv, true, Beside::nothing()).await;
        answer!(results, &outcome);
        if let Some(c) = outcome.as_ref().err().and_then(Refusal::clash) {
            write_conflict(results.get().init_conflict(), c)?;
        }
        Ok(())
    }

    async fn invoke_with_blob(
        self: Rc<Self>,
        params: InvokeWithBlobParams,
        mut results: InvokeWithBlobResults,
    ) -> Result<(), capnp::Error> {
        let p = params.get()?;
        let mut inv = invocation(p.get_command()?, p.get_record()?, p.get_args()?)?;
        inv.expect = RevisionToken::from_wire_text(&name(p.get_expect()?)?);
        let step = read_step(p.get_step()?)?;
        inv.step = (!(step.run.is_empty() && step.step.is_empty())).then_some(step);
        // Holding the capability reads nothing from it; the gate runs before the first call on it.
        let source = p.get_source()?;
        let outcome = self.write_with_blob(inv, source, Beside::nothing()).await;
        answer!(results, &outcome);
        if let Some(c) = outcome.as_ref().err().and_then(Refusal::clash) {
            write_conflict(results.get().init_conflict(), c)?;
        }
        Ok(())
    }

    async fn revert(
        self: Rc<Self>,
        params: RevertParams,
        mut results: RevertResults,
    ) -> Result<(), capnp::Error> {
        let p = params.get()?;
        let change = read_change_id(p.get_change()?)?;
        let step = read_step(p.get_step()?)?;
        let outcome = Conn::revert(&self, &change, step).await;
        answer!(results, &outcome);
        if let Some(c) = outcome.as_ref().err().and_then(Refusal::clash) {
            write_conflict(results.get().init_conflict(), c)?;
        }
        Ok(())
    }

    async fn changes(
        self: Rc<Self>,
        params: ChangesParams,
        mut results: ChangesResults,
    ) -> Result<(), capnp::Error> {
        let p = params.get()?;
        let mut query = ChangesQuery::default();
        query.run = name(p.get_run()?)?;
        query.scope = name(p.get_scope()?)?;
        query.cursor = cursor_text(p.get_cursor()?)?;
        query.limit = p.get_limit();
        let page = Conn::changes(&self, query)
            .await
            .map_err(|r| refusal_error(&r))?;
        let mut out = results.get();
        let mut items = out
            .reborrow()
            .init_items(u32::try_from(page.changes.len()).unwrap_or(0));
        for (i, c) in (0..).zip(&page.changes) {
            write_change_ref(items.reborrow().get(i), c)?;
        }
        write_cursor(out.init_next(), &page.next);
        Ok(())
    }

    async fn introduce(
        self: Rc<Self>,
        params: IntroduceParams,
        _: IntroduceResults,
    ) -> Result<(), capnp::Error> {
        let p = params.get()?;
        let (program, instance, device) = (
            p.get_program()?.to_str()?,
            p.get_instance()?.to_str()?,
            p.get_device()?.to_str()?,
        );
        if [program, instance, device]
            .iter()
            .any(|t| t.len() > NAME.max)
        {
            return Err(invalid_request("introduce: a text is too long"));
        }
        let claimed = Claimed::new(program, instance, device);
        // Only `claimed` changes (history and undo); the person and the actor stay what the connection said.
        self.seat
            .as_ref()
            .ok_or_else(|| refusal_error(&Refusal::forbidden("no-person")))?
            .introduce(claimed);
        Ok(())
    }

    async fn watch(
        self: Rc<Self>,
        params: WatchParams,
        mut results: WatchResults,
    ) -> Result<(), capnp::Error> {
        let p = params.get()?;
        let (form, scope) = (name(p.get_form()?)?, name(p.get_scope()?)?);
        let sink = p.get_sink()?;
        let cx = self.context().map_err(|r| refusal_error(&r))?;
        let follow = self
            .follow(&cx, &form, &scope)
            .await
            .map_err(|r| refusal_error(&r))?;
        // The feed is gone for good: nothing could ever be told to a new subscriber (503).
        if self.hub.is_closed() {
            let closed =
                Refusal::saying(&own_kinds::FEED_CLOSED, "the feed of the module is closed");
            return Err(refusal_error(&leaving(closed)));
        }
        results
            .get()
            .set_subscription(self.hub.subscribe(cx, follow, sink));
        Ok(())
    }
}
