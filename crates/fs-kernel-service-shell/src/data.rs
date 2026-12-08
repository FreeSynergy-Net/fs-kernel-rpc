//! The data folder of a module, after it was checked.
//!
//! Pattern: Value Object - holding one means the folder is private and the path is the checked one.

use std::io;
use std::path::{Path, PathBuf};

/// Pattern: Value Object - a data folder that went through [`fs_rpc::prepare_data_dir`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataDir(PathBuf);

impl DataDir {
    /// Make or check `dir` (see [`fs_rpc::prepare_data_dir`]).
    ///
    /// # Errors
    /// The folder is not private, or the file system refuses.
    pub fn prepare(dir: &Path) -> io::Result<Self> {
        Ok(Self(fs_rpc::prepare_data_dir(dir)?))
    }

    /// The canonical path to use.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }
}
