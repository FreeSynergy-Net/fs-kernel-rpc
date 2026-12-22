//! The Unix socket as a [`Way`]: the address and the two ends, over the socket of `unix.rs`.
//!
//! Pattern: Strategy - one way among the ways of the system; see [`Way`].

use std::io;
use std::path::PathBuf;

use futures::future::LocalBoxFuture;

use super::endpoint::Endpoint;
use super::unix::{Unix, bind_socket, default_socket};
use fs_kernel_types::{CheckedName as _, ProviderName};
use fs_kernel_way::{Link, Listener, Way, WayAddress};

/// Pattern: Strategy - the Unix socket way: an address is a path (`$XDG_RUNTIME_DIR/freesynergy/<program>.sock`), the caller of a
/// link is read with `SO_PEERCRED`.
#[derive(Clone, Copy, Debug, Default)]
pub struct UnixWay;

impl Way for UnixWay {
    fn address(&self, program: &ProviderName) -> Option<WayAddress> {
        default_socket(program.as_str()).map(|path| WayAddress::of_way(path.to_string_lossy()))
    }

    fn listen(&self, at: &WayAddress) -> LocalBoxFuture<'_, io::Result<Box<dyn Listener>>> {
        let path = PathBuf::from(at.text());
        Box::pin(async move { Ok(Box::new(bind_socket(&path).await?) as Box<dyn Listener>) })
    }

    fn connect(&self, at: &WayAddress) -> LocalBoxFuture<'_, io::Result<Box<dyn Link>>> {
        let path = PathBuf::from(at.text());
        Box::pin(async move { Ok(Box::new(Unix::connect(&path).await?) as Box<dyn Link>) })
    }
}
