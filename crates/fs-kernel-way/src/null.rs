//! The way that has none: every listen and connect is refused.
//!
//! Pattern: Null Object - for a platform without sockets (wasm32), a test, or a root that wants a door that serves nobody.

use std::io;

use fs_kernel_types::ProviderName;
use futures::future::LocalBoxFuture;

use crate::{CompanionPart, Link, Listener, Way, WayAddress};

/// The token of the refusal, in the text of the `io::Error` (kind `Unsupported`).
const REFUSED: &str = "way-unsupported";

/// A way that listens and connects nowhere.
#[derive(Clone, Copy, Debug, Default)]
pub struct NullWay;

impl Way for NullWay {
    fn address(&self, _program: &ProviderName) -> Option<WayAddress> {
        None
    }

    fn companion(&self, _at: &WayAddress, _part: CompanionPart) -> Option<WayAddress> {
        None
    }

    fn listen(&self, _at: &WayAddress) -> LocalBoxFuture<'_, io::Result<Box<dyn Listener>>> {
        Box::pin(std::future::ready(Err(io::Error::new(
            io::ErrorKind::Unsupported,
            REFUSED,
        ))))
    }

    fn connect(&self, _at: &WayAddress) -> LocalBoxFuture<'_, io::Result<Box<dyn Link>>> {
        Box::pin(std::future::ready(Err(io::Error::new(
            io::ErrorKind::Unsupported,
            REFUSED,
        ))))
    }
}
