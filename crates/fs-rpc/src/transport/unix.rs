//! The per-system places of Unix that stay in the door until the OS parts take them: the data folder. The Unix socket itself (listen, accept, connect) is the way of the
//! crate `fs-os-unix-way`; the door is handed it.
//!
//! Pattern: Facade (small free functions, one per job).

use std::path::{Path, PathBuf};

use super::unix_dir::prepare_private;
use fs_kernel_trusted_path::DataDirError;

pub(crate) fn prepare_data_dir(dir: &Path) -> Result<PathBuf, DataDirError> {
    prepare_private(dir)
}
