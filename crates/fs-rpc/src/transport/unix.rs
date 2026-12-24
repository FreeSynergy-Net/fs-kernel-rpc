//! The per-system places of Unix that stay in the door until the OS parts take them: the data folder. The Unix socket itself (listen, accept, connect) is the way of the
//! crate `fs-os-unix-way`; the door is handed it.
//!
//! Pattern: Facade (small free functions, one per job).

use std::path::{Path, PathBuf};

use super::unix_dir::prepare_private;
use fs_kernel_trusted_path::DataDirError;

pub(crate) fn default_data_dir(program: &str) -> Option<PathBuf> {
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    let base = set("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| set("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(base.join("freesynergy").join(program))
}

pub(crate) fn prepare_data_dir(dir: &Path) -> Result<PathBuf, DataDirError> {
    prepare_private(dir)
}
