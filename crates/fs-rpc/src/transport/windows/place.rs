//! Places and path forms of the Windows pipe side: the folder of a user's own files and the plain form of a path.
//!
//! Pattern: Utility - two small pure helpers, no state.

use std::path::PathBuf;

/// The folder for the files that belong to a pipe, below the user's own `%LOCALAPPDATA%`, made private; `None` when there is
/// none: a pipe's files are never put in the temporary folder (it is world-writable, so it is not a trusted place) and the
/// caller refuses.
pub(super) fn run_dir() -> Option<PathBuf> {
    local_run_dir(std::env::var_os("LOCALAPPDATA")?.as_os_str())
        .filter(|dir| fs_kernel_trusted_path::windows::acl::make_private(dir).is_ok())
}

/// The run folder below `base` (the value of `%LOCALAPPDATA%`), or `None` for an empty or a RELATIVE value (a relative one would put
/// the folder below the working directory, which is not the user's own place). Pure: nothing is created.
pub(super) fn local_run_dir(base: &std::ffi::OsStr) -> Option<PathBuf> {
    let base = PathBuf::from(base);
    base.is_absolute()
        .then(|| base.join("FreeSynergy").join("run"))
}

/// `\\?\C:\x` as `C:\x`: what a program shows and compares is the plain form.
pub(super) fn plain(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => PathBuf::from(rest),
        _ => path,
    }
}
