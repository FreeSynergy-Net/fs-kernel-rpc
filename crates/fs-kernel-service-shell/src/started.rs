//! The start value of the real doors, made in one place for `serve` and `serve_late`.
//!
//! Pattern: Factory Method - the one build of `fs_rpc::Start` in a service: actor, ending, owner and the declared read
//! links over the neighbours' sockets.
//!
//! SECURITY: until step 2 (CHECKLIST.md) such a link reads on the person's seat. A sample builds no start value and gets
//! no link.

use std::io;

use fs_kernel_types::{CheckedName as _, PersonRef};
use fs_rpc::{OsUserIsPerson, Serving, Start, default_socket, socket_neighbours};

use crate::DoorStart;
use fs_rpc::PrivateDataDir;

/// The start value of `service` over `data`, for the owner `me`.
///
/// # Errors
/// `PermissionDenied`: the module declares a read link that is not listed.
pub(crate) fn start_value<S: DoorStart>(
    service: &S,
    data: &PrivateDataDir,
    serving: &Serving,
    me: Option<PersonRef>,
) -> io::Result<Start> {
    let mut value = Start::new(data.clone(), OsUserIsPerson).with_serving(serving);
    if let Some(me) = me {
        value = value.with_owner(me);
    }
    let program = service.identity().program;
    let neighbours = socket_neighbours(
        &service.provider(),
        &service.reads_at(),
        |module| default_socket(module.as_str()),
        move |line| eprintln!("{program}: {line}"),
    )?;
    Ok(value.with_neighbours(neighbours))
}
