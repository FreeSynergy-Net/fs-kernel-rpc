//! Where a program listens and how it is reached: one way per system behind [`Way`](fs_kernel_way::Way), plus the per-system
//! places and process jobs that stay private until the OS parts take them (a data folder, a file next to the place, the process
//! of a server, the stop signal). Nothing here aliases "the system": a program is handed the way it uses.
//! Pattern: Facade (declarations).

mod peer;
#[cfg(unix)]
mod unix;
#[cfg(unix)]
mod unix_dir;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(crate) use windows::beat;

pub(super) use peer::bootstrap_for;
pub use peer::{PerConnection, Shared, own_user_id};
#[cfg(unix)]
pub(crate) use unix::{default_data_dir, prepare_data_dir};
#[cfg(windows)]
pub use windows::WindowsWay;
#[cfg(windows)]
pub(crate) use windows::{default_data_dir, prepare_data_dir};

/// The check of this system's private folders (port [`PrivateFolderCheck`] of `fs-kernel-trusted-path`). Interim home: the OS code
/// moves to the OS crate of the family (`fs-os-linux` / `fs-os-windows`, module `link`) with step P2; the root wires it then.
///
/// The control of the `compile_fail` row on the port: the SAME implementation as an `unsafe impl` compiles (so the refusal of the safe
/// one is the `unsafe` and nothing else). This example is a control only; the one real implementation of a release tree is this one
/// (`tests/private_folder_impls.rs` of `fs-kernel-trusted-path` scans every crate of the repo for any other).
///
/// ```no_run
/// use std::path::{Path, PathBuf};
/// use fs_kernel_trusted_path::{DataDirError, PrivateFolderCheck};
///
/// struct Control;
/// // SAFETY: a control that is never run.
/// unsafe impl PrivateFolderCheck for Control {
///     fn prepare(&self, dir: &Path) -> Result<PathBuf, DataDirError> {
///         Ok(dir.to_path_buf())
///     }
/// }
/// ```
#[derive(Clone, Copy, Debug, Default)]
pub struct HostFolderCheck;

// SAFETY: `prepare` below looks at the real folder through a file descriptor (Unix) or sets the ACL (Windows) and answers only what it
// made private.
unsafe impl fs_kernel_trusted_path::PrivateFolderCheck for HostFolderCheck {
    fn prepare(
        &self,
        dir: &std::path::Path,
    ) -> Result<std::path::PathBuf, fs_kernel_trusted_path::DataDirError> {
        prepare_data_dir(dir)
    }
}

/// The folder check of this system, for the root to hand to `PrivateDataDir::prepare`.
#[must_use]
pub const fn host_folder_check() -> HostFolderCheck {
    HostFolderCheck
}
