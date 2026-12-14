//! The borders of a `where`: read from the wire, or handed over a linked link - whole or refused whole.
//!
//! Pattern: Interpreter (the wire tree becomes a [`ConditionSpec`]) behind a Guard Clause for its size. Deviation: it only
//! reads; what the tree means is asked in `filter_door.rs`.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_kernel_interfaces::common_capnp::condition_spec;
use fs_kernel_interfaces::module::{Refusal, Value};
use fs_kernel_interfaces::object::ConditionSpec;
#[cfg(doc)]
use fs_kernel_interfaces::object::{SPEC_ARGS_MAX, SPEC_DEPTH_MAX, SPEC_NODES_MAX, SPEC_TEXT_MAX};

use super::wire::{WHERE_ARGS, WHERE_DEPTH, WHERE_NODES, WHERE_TEXT, bad_arguments as beyond};

fn text(r: capnp::Result<capnp::text::Reader<'_>>) -> Result<String, Refusal> {
    let t = r
        .ok()
        .and_then(|t| t.to_str().ok())
        .ok_or_else(|| beyond("where: not text"))?;
    WHERE_TEXT.admit(t.len())?;
    Ok(t.to_owned())
}

/// Read a `where` whole or refuse it whole. `seen` counts the nodes read so far.
fn node(
    r: condition_spec::Reader<'_>,
    depth: usize,
    seen: &mut usize,
) -> Result<ConditionSpec, Refusal> {
    WHERE_DEPTH.admit(depth)?;
    *seen += 1;
    WHERE_NODES.admit(*seen)?;
    let unreadable = |_| beyond("where: not readable");
    let mut spec = ConditionSpec::default();
    spec.kind = text(r.get_kind())?;
    let args = r.get_args().map_err(unreadable)?;
    WHERE_ARGS.admit(args.len() as usize)?;
    for a in args {
        spec.args
            .push(Value::new(&text(a.get_path())?, &text(a.get_text())?));
    }
    for part in r.get_parts().map_err(unreadable)? {
        spec.parts.push(node(part, depth + 1, seen)?);
    }
    Ok(spec)
}

/// The `where` of a `page` call as a [`ConditionSpec`], within the borders of the contract.
///
/// # Errors
/// `bad-arguments` 400: deeper than [`SPEC_DEPTH_MAX`], more nodes than [`SPEC_NODES_MAX`], more arguments than
/// [`SPEC_ARGS_MAX`], a text longer than [`SPEC_TEXT_MAX`], or not readable. A part is never dropped.
pub(super) fn read_where(r: condition_spec::Reader<'_>) -> Result<ConditionSpec, Refusal> {
    node(r, 1, &mut 0)
}

/// The same borders for a `where` that came over no wire (a linked link). It stops at the first one crossed, so it
/// never walks deeper than [`SPEC_DEPTH_MAX`] allows.
///
/// # Errors
/// `bad-arguments` 400: as [`read_where`].
pub(super) fn within(spec: &ConditionSpec) -> Result<(), Refusal> {
    fn walk(spec: &ConditionSpec, depth: usize, seen: &mut usize) -> Result<(), Refusal> {
        WHERE_DEPTH.admit(depth)?;
        *seen += 1;
        WHERE_NODES.admit(*seen)?;
        WHERE_TEXT.admit(spec.kind.len())?;
        WHERE_ARGS.admit(spec.args.len())?;
        for a in &spec.args {
            WHERE_TEXT.admit(a.path.len())?;
            WHERE_TEXT.admit(a.text.len())?;
        }
        spec.parts.iter().try_for_each(|p| walk(p, depth + 1, seen))
    }
    walk(spec, 1, &mut 0)
}
