//! `TreeAsk` and `Node` on the wire.
//!
//! Pattern: Adapter - Cap'n Proto <-> the contract's values; nothing is decided here (that is `tree.rs`).

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_kernel_interfaces::formsource_capnp::{node, tree_ask};
use fs_kernel_interfaces::module::{HiddenReason, Refusal};
use fs_kernel_interfaces::object::{ABOUT_RECORD, Disclosure, Node, ObjectRef, TreeAsk};
use fs_kernel_types::{CheckedName as _, KindName};

use super::wire::{ARGUMENTS, CURSOR, NAME, bad_arguments, write_hidden};

fn text(
    r: capnp::Result<capnp::text::Reader<'_>>,
    bound: super::wire::Bound,
) -> Result<String, Refusal> {
    let t = r
        .ok()
        .and_then(|t| t.to_str().ok())
        .ok_or_else(|| bad_arguments("tree: not text"))?;
    bound.admit(t.len())?;
    Ok(t.to_owned())
}

/// Read an ask whole or refuse it whole. A name of the door's own facts (`about.`) is not a field somebody asks for.
pub(super) fn read_tree_ask(r: tree_ask::Reader<'_>) -> Result<TreeAsk, Refusal> {
    let unreadable = |_| bad_arguments("tree: not readable");
    let asked = r.get_asked().map_err(unreadable)?;
    let listed = asked.get_fields().map_err(unreadable)?;
    ARGUMENTS.admit(listed.len() as usize)?;
    let about = ABOUT_RECORD.split_inclusive('.').next().unwrap_or_default();
    let mut fields = Vec::new();
    for field in listed {
        let field = text(field, NAME)?;
        if field.starts_with(about) {
            return Err(bad_arguments("tree: not a field"));
        }
        fields.push(field);
    }
    let disclosure = if asked.get_everything() {
        Disclosure::everything()
    } else {
        Disclosure::only(fields)
    };
    let kind = KindName::parse(&text(r.get_kind(), NAME)?)
        .map_err(|_| bad_arguments("tree: not a kind"))?;
    let root = ObjectRef::new(kind, &text(r.get_root(), NAME)?);
    let mut ask = TreeAsk::new(&root, &text(r.get_form(), NAME)?, r.get_depth(), disclosure);
    ask.after = text(r.get_after(), CURSOR)?;
    Ok(ask)
}

fn count(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(0)
}

/// Write `n` and what hangs on it (the door bounds the depth).
pub(super) fn write_node(mut out: node::Builder<'_>, n: &Node) {
    out.set_id(n.id.as_str());
    out.set_kind(n.kind.as_str());
    out.set_role(n.role.as_str());
    out.set_more(n.more.as_str());
    let mut values = out.reborrow().init_values(count(n.values.len()));
    for (i, v) in (0..).zip(&n.values) {
        let mut e = values.reborrow().get(i);
        e.set_path(v.path.as_str());
        e.set_text(v.text.as_str());
    }
    let mut hidden = out.reborrow().init_hidden(count(n.hidden.len()));
    for (i, h) in (0..).zip(&n.hidden) {
        let reason: HiddenReason = h.reason;
        write_hidden(hidden.reborrow().get(i), &h.path, reason);
    }
    let mut children = out.init_children(count(n.children.len()));
    for (i, child) in (0..).zip(&n.children) {
        write_node(children.reborrow().get(i), child);
    }
}
