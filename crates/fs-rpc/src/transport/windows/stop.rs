//! The request to stop this program on Windows: Ctrl-C, Ctrl-Break, a closed console, a shutdown.
//!
//! Pattern: Strategy ([`StopSignal`] of the Windows way).

use std::io;

use fs_kernel_way::StopSignal;
use futures::future::LocalBoxFuture;

/// The console handlers of tokio, registered at once.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct WindowsStop;

impl StopSignal for WindowsStop {
    fn register(&self) -> io::Result<LocalBoxFuture<'static, ()>> {
        Ok(Box::pin(super::stop_signal()?))
    }
}
