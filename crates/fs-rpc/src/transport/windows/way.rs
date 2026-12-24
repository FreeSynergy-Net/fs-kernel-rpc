//! The Windows named pipe as a [`Way`]: the address and the two ends, over the pipe of `windows.rs`.
//!
//! Pattern: Strategy - one way among the ways of the system; see [`Way`].

use std::io;
use std::path::PathBuf;

use futures::future::LocalBoxFuture;

use super::stop::WindowsStop;
use super::{ServerPipe, bind_socket, companion, connect, default_socket};
use fs_kernel_types::{CheckedName as _, ProviderName};
use fs_kernel_way::{CompanionPart, Instances, Link, Listener, StopSignal, Way, WayAddress};

/// Pattern: Strategy - the Windows named pipe way: an address is the pipe name `\\.\pipe\freesynergy-<sid>-<program>`, the caller of
/// a link is the token of the pipe client's process.
#[derive(Clone, Copy, Debug, Default)]
pub struct WindowsWay;

impl Way for WindowsWay {
    fn address(&self, program: &ProviderName) -> Option<WayAddress> {
        default_socket(program.as_str()).map(|path| WayAddress::of_way(path.to_string_lossy()))
    }

    fn companion(&self, at: &WayAddress, part: CompanionPart) -> Option<WayAddress> {
        // The heartbeat is a pipe of its own (`<pipe>.beat`); the lease and the log are FILES (a pipe has no folder): in the
        // person's own folder, named from the pipe.
        match part {
            CompanionPart::Beat => {
                Some(WayAddress::of_way(format!("{}.{}", at.text(), part.word())))
            }
            _ => companion(std::path::Path::new(at.text()), part.word())
                .map(|file| WayAddress::of_way(file.to_string_lossy())),
        }
    }

    fn instances(&self) -> &dyn Instances {
        self
    }

    fn stop_signal(&self) -> &dyn StopSignal {
        &WindowsStop
    }

    fn listen(&self, at: &WayAddress) -> LocalBoxFuture<'_, io::Result<Box<dyn Listener>>> {
        let path = PathBuf::from(at.text());
        Box::pin(async move { Ok(Box::new(bind_socket(&path).await?) as Box<dyn Listener>) })
    }

    fn connect(&self, at: &WayAddress) -> LocalBoxFuture<'_, io::Result<Box<dyn Link>>> {
        let path = PathBuf::from(at.text());
        Box::pin(async move { Ok(Box::new(ServerPipe(connect(&path).await?)) as Box<dyn Link>) })
    }
}
