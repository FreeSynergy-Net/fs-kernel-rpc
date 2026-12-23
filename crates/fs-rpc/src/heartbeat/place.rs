//! Where the heartbeat of a server is: the second place its way makes.
//!
//! Pattern: Facade over [`Reach::companion`] - the heartbeat never builds a path or a pipe name from the text of the address; the
//! way says where it is, and a way with no such place answers `Unsupported`.

use std::io;

use fs_kernel_way::{CompanionPart, WayAddress};

use crate::way::Reach;

/// The part name of the heartbeat's place.
const PART: CompanionPart = CompanionPart::Beat;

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

#[cfg(test)]
mod tests {
    use std::io;
    use std::sync::Arc;

    use fs_kernel_types::ProviderName;
    use fs_kernel_way::{Link, Listener, Way, WayAddress};
    use futures::future::LocalBoxFuture;

    use super::beat_place;
    use crate::way::Reach;

    /// A way with the default second place and nothing else.
    struct Plain;

    impl Way for Plain {
        fn address(&self, _: &ProviderName) -> Option<WayAddress> {
            None
        }

        fn listen(&self, _: &WayAddress) -> LocalBoxFuture<'_, io::Result<Box<dyn Listener>>> {
            Box::pin(async { Err(io::ErrorKind::Unsupported.into()) })
        }

        fn connect(&self, _: &WayAddress) -> LocalBoxFuture<'_, io::Result<Box<dyn Link>>> {
            Box::pin(async { Err(io::ErrorKind::Unsupported.into()) })
        }
    }

    /// The heartbeat never sits on the work place: for a pipe-like and a file-like address the place differs from the address
    /// and the two keep apart (the Windows pipe name of each differs too, row in `server_windows_tests.rs`). Hand mutant (killed
    /// here): `beat_place` answers the work address itself.
    #[test]
    fn the_heartbeat_place_is_never_the_work_place() {
        for text in [
            r"\\.\pipe\freesynergy-s-p",
            r"C:\tmp\p.sock",
            "/run/u/p.sock",
        ] {
            let reach = Reach::named(Arc::new(Plain), text);
            let place = beat_place(&reach).expect("a place");
            assert_ne!(&place, reach.address(), "{text}");
            assert!(place.text().starts_with(text), "{text}");
        }
    }
}
