//! The Windows named pipe as a [`Way`]: the address and the two ends, over the pipe of `windows.rs`.
//!
//! Pattern: Strategy - one way among the ways of the system; see [`Way`].

use std::io;
use std::path::PathBuf;

use futures::future::LocalBoxFuture;

use super::super::endpoint::Endpoint;
use super::{ServerPipe, Windows, bind_socket, default_socket};
use fs_kernel_types::{CheckedName as _, ProviderName};
use fs_kernel_way::{Link, Listener, Way, WayAddress};

/// Pattern: Strategy - the Windows named pipe way: an address is the pipe name `\\.\pipe\freesynergy-<sid>-<program>`, the caller of
/// a link is the token of the pipe client's process.
#[derive(Clone, Copy, Debug, Default)]
pub struct WindowsWay;

impl Way for WindowsWay {
    fn address(&self, program: &ProviderName) -> Option<WayAddress> {
        default_socket(program.as_str()).map(|path| WayAddress::of_way(path.to_string_lossy()))
    }

    fn listen(&self, at: &WayAddress) -> LocalBoxFuture<'_, io::Result<Box<dyn Listener>>> {
        let path = PathBuf::from(at.text());
        Box::pin(async move { Ok(Box::new(bind_socket(&path).await?) as Box<dyn Listener>) })
    }

    fn connect(&self, at: &WayAddress) -> LocalBoxFuture<'_, io::Result<Box<dyn Link>>> {
        let path = PathBuf::from(at.text());
        Box::pin(async move {
            Ok(Box::new(ServerPipe(Windows::connect(&path).await?)) as Box<dyn Link>)
        })
    }
}
