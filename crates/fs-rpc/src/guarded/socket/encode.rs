//! The asks of a socket link on the wire.
//!
//! Pattern: Adapter - the contract's values to Cap'n Proto, the client side of `wire_read.rs` and `tree_wire.rs`.

use fs_kernel_interfaces::common_capnp::condition_spec;
use fs_kernel_interfaces::formsource_capnp::{form_source, tree_ask};
use fs_kernel_interfaces::module::PageQuery;
use fs_kernel_interfaces::object::{ConditionSpec, TreeAsk};
use fs_kernel_types::CheckedName as _;

use super::super::wire::write_cursor;
use super::super::{where_wire, wire};

pub(super) fn page(
    mut out: form_source::page_params::Builder<'_>,
    query: &PageQuery,
) -> capnp::Result<()> {
    out.set_form(query.form.as_str());
    out.set_scope(query.scope.as_str());
    write_cursor(out.reborrow().init_cursor(), &query.cursor);
    out.set_limit(query.limit);
    if let Some(named) = &query.source_type {
        out.set_type(named.as_str());
    }
    if let Some(filter) = &query.filter {
        where_wire::within(filter).map_err(|r| wire::refusal_error(&r))?;
        condition(out.init_where(), filter);
    }
    Ok(())
}

fn count(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}

/// The caller has checked the borders ([`where_wire::within`]), so this walks a bounded tree.
fn condition(mut out: condition_spec::Builder<'_>, spec: &ConditionSpec) {
    out.set_kind(spec.kind.as_str());
    let mut args = out.reborrow().init_args(count(spec.args.len()));
    for (i, v) in (0..).zip(&spec.args) {
        let mut e = args.reborrow().get(i);
        e.set_path(v.path.as_str());
        e.set_text(v.text.as_str());
    }
    let mut parts = out.init_parts(count(spec.parts.len()));
    for (i, part) in (0..).zip(&spec.parts) {
        condition(parts.reborrow().get(i), part);
    }
}

/// The contract's `Disclosure` does not list its fields, so everything is asked and [`decode::shown`](super::decode::shown)
/// keeps what was asked for.
pub(super) fn tree(mut out: tree_ask::Builder<'_>, ask: &TreeAsk) {
    out.set_kind(ask.kind.as_str());
    out.set_root(ask.root.as_str());
    out.set_form(ask.form.as_str());
    out.set_depth(ask.depth);
    out.set_after(ask.after.as_str());
    out.init_asked().set_everything(true);
}
