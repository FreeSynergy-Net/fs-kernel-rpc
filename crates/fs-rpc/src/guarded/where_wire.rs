//! Reading a `where` from the wire, whole or refused whole.
//!
//! Pattern: Interpreter (the wire tree becomes a [`ConditionSpec`]) behind a Guard Clause for its size. Deviation: it only
//! reads; what the tree means is asked in `filter_door.rs`.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_interfaces::common_capnp::condition_spec;
use fs_interfaces::module::{Refusal, Value};
use fs_interfaces::object::ConditionSpec;

/// The deepest tree of a `where` this wrapper reads.
pub const WHERE_MAX_DEPTH: usize = 8;
/// The most nodes (combinators and leaves) of a `where` this wrapper reads.
pub const WHERE_MAX_NODES: usize = 64;
/// The most arguments of one leaf.
pub const WHERE_MAX_ARGS: usize = 8;
/// The longest kind, argument name or argument text, in bytes.
pub const WHERE_MAX_TEXT: usize = 1024;

/// The refusal of a `where` that is too deep, too large or not readable: `bad-arguments` 400. It is refused, never cut.
fn beyond(detail: &str) -> Refusal {
    let mut r = Refusal::default();
    r.kind = "bad-arguments".into();
    r.status = 400;
    r.detail = detail.into();
    r
}

fn text(r: capnp::Result<capnp::text::Reader<'_>>) -> Result<String, Refusal> {
    let t = r
        .ok()
        .and_then(|t| t.to_str().ok())
        .ok_or_else(|| beyond("where: not text"))?;
    if t.len() > WHERE_MAX_TEXT {
        return Err(beyond("where: a text is too long"));
    }
    Ok(t.to_owned())
}

/// Read a `where` whole or refuse it whole. `left` counts the nodes that may still be read.
fn node(
    r: condition_spec::Reader<'_>,
    depth: usize,
    left: &mut usize,
) -> Result<ConditionSpec, Refusal> {
    if depth > WHERE_MAX_DEPTH {
        return Err(beyond("where: too deep"));
    }
    *left = left
        .checked_sub(1)
        .ok_or_else(|| beyond("where: too large"))?;
    let unreadable = |_| beyond("where: not readable");
    let mut spec = ConditionSpec::default();
    spec.kind = text(r.get_kind())?;
    let args = r.get_args().map_err(unreadable)?;
    if args.len() as usize > WHERE_MAX_ARGS {
        return Err(beyond("where: too many arguments"));
    }
    for a in args {
        spec.args
            .push(Value::new(&text(a.get_path())?, &text(a.get_text())?));
    }
    for part in r.get_parts().map_err(unreadable)? {
        spec.parts.push(node(part, depth + 1, left)?);
    }
    Ok(spec)
}

/// The `where` of a `page` call as a [`ConditionSpec`], within the maximum of this wrapper.
///
/// # Errors
/// `bad-arguments` 400: deeper than [`WHERE_MAX_DEPTH`], more nodes than [`WHERE_MAX_NODES`], more arguments than
/// [`WHERE_MAX_ARGS`], a text longer than [`WHERE_MAX_TEXT`], or not readable. A part is never dropped.
pub(super) fn read_where(r: condition_spec::Reader<'_>) -> Result<ConditionSpec, Refusal> {
    let mut left = WHERE_MAX_NODES;
    node(r, 1, &mut left)
}
