//! The file next to a way's address. Pattern: Facade over the per-system places of this system.

use std::path::PathBuf;

use crate::way::Reach;

/// A file that belongs to the place of a program (`x.sock` and its `lease` or `log`): next to the socket on Unix; in the person's
/// own folder `%LOCALAPPDATA%\\FreeSynergy\\run` on Windows, where a pipe has no folder to put it in.
#[must_use]
pub fn companion_path(reach: &Reach, extension: &str) -> PathBuf {
    super::companion(reach.path(), extension)
}
