//! Places and path forms of the Windows pipe side: the folder of a user's own files and the plain form of a path.
//!
//! Pattern: Utility - two small pure helpers, no state.

use std::path::PathBuf;

use fs_kernel_trusted_path::windows::sid;

/// A folder of this user's own for the files that belong to a pipe: below `%LOCALAPPDATA%`, else in a private folder of the
/// temporary one.
pub(super) fn run_dir() -> PathBuf {
    let local = std::env::var_os("LOCALAPPDATA")
        .filter(|v| !v.is_empty())
        .map(|b| PathBuf::from(b).join("FreeSynergy").join("run"));
    if let Some(dir) =
        local.filter(|d| fs_kernel_trusted_path::windows::acl::make_private(d).is_ok())
    {
        return dir;
    }
    let who = sid::my_sid_text().unwrap_or_default();
    let dir = std::env::temp_dir().join(format!("FreeSynergy-run-{who}"));
    // If this fails too, the caller's attempt to make its file says why.
    let _ = fs_kernel_trusted_path::windows::acl::make_private(&dir);
    dir
}

/// `\\?\C:\x` as `C:\x`: what a program shows and compares is the plain form.
pub(super) fn plain(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => PathBuf::from(rest),
        _ => path,
    }
}
