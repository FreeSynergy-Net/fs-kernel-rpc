//! Where the heartbeat of a server is: the second place its way makes.
//!
//! Pattern: Facade over [`Reach::companion`] - the heartbeat never builds a path or a pipe name from the text of the address; the
//! way says where it is, and a way with no such place answers `Unsupported`.

use std::io;

use fs_kernel_way::WayAddress;

use crate::way::Reach;

/// The part name of the heartbeat's place.
const PART: &str = "beat";

/// The place of the heartbeat of the server at `socket`, made by its way.
///
/// # Errors
/// `Unsupported`: the way has no second place.
pub(super) fn beat_place(socket: &Reach) -> io::Result<WayAddress> {
    socket.companion(PART).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::Unsupported,
            "this way has no place for a heartbeat",
        )
    })
}
