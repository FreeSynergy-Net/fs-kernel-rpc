//! The incoming side of the wire: what a caller sent, measured on the Cap'n Proto reader BEFORE it is copied.
//!
//! Pattern: Adapter behind a Guard Clause - the other half of `wire.rs`; the rows it asks are the bounds table there.
//! Deviation: none.

use capnp::Result;
use fs_kernel_interfaces::common_capnp::{cursor, uuid as uuid_wire};
use fs_kernel_interfaces::formsource_capnp::{step_ref, value};
use fs_kernel_interfaces::module::{Invocation, StepRef, TargetType, Value};

use super::wire::{ARGUMENTS, Bound, CURSOR, NAME, bad_arguments, refusal_error};
use crate::ids::read_uuid;
use crate::page::check_intake;
use crate::problem::invalid_request;

fn admit(bound: Bound, len: usize) -> Result<()> {
    bound.admit(len).map_err(|r| refusal_error(&r))
}

/// A name of a caller (`NAME` of the table).
pub(super) fn name(r: capnp::text::Reader<'_>) -> Result<String> {
    admit(NAME, r.len())?;
    Ok(r.to_string()?)
}

/// The `type` a `FormSource.page` asker names: the type of its source. Empty = not named (an asker from before the field), so
/// the form key alone decides, as it always did. `TargetType::parse` refuses only the empty text, so any other text is a type
/// as far as the wire goes; one the module does not serve ends as `unknown-form` 404 at the module (fails closed).
pub(super) fn source_type(r: capnp::text::Reader<'_>) -> Result<Option<TargetType>> {
    let wire = name(r)?;
    if wire.is_empty() {
        return Ok(None);
    }
    Ok(TargetType::parse(&wire))
}

pub(super) fn read_values(
    list: capnp::struct_list::Reader<'_, value::Owned>,
) -> Result<Vec<Value>> {
    admit(ARGUMENTS, list.len() as usize)?;
    list.iter()
        .map(|v| {
            let path = name(v.get_path()?)?;
            Ok(Value::new(&path, v.get_text()?.to_str()?))
        })
        .collect()
}

pub(super) fn read_step(r: step_ref::Reader<'_>) -> Result<StepRef> {
    Ok(StepRef::new(&name(r.get_run()?)?, &name(r.get_step()?)?))
}

/// The change id as the module knows it (UUID text); all zero is "none" and refused.
pub(super) fn read_change_id(r: uuid_wire::Reader<'_>) -> Result<String> {
    read_uuid(r)
        .map(|u| u.to_string())
        .ok_or_else(|| invalid_request("change is missing"))
}

pub(super) fn cursor_text(r: cursor::Reader<'_>) -> Result<String> {
    let bytes = r.get_opaque()?;
    admit(CURSOR, bytes.len())?;
    Ok(std::str::from_utf8(bytes)
        .map_err(|_| refusal_error(&bad_arguments("cursor is not valid")))?
        .to_owned())
}

pub(super) fn invocation(
    command: capnp::text::Reader<'_>,
    record: capnp::text::Reader<'_>,
    args: capnp::struct_list::Reader<'_, value::Owned>,
) -> Result<Invocation> {
    let (command, record) = (command.to_string()?, name(record)?);
    let args = read_values(args)?;
    check_intake(
        args.iter()
            .map(|v| v.path.len() + v.text.len())
            .sum::<usize>()
            + command.len()
            + record.len(),
    )?;
    let mut inv = Invocation::default();
    inv.command = command;
    inv.record = (!record.is_empty()).then_some(record);
    inv.args = args;
    Ok(inv)
}
