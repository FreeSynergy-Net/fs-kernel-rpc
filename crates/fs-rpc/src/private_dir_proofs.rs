//! Proofs about the data folder type (it lives in `fs-kernel-trusted-path`): the helper of the in-crate tests and the compile-fail rows.
//!
//! Pattern: Test support (a shared folder root) plus compile-fail rows.

/// The root of the data folders of the in-crate tests: one private folder for the whole test process.
#[cfg(test)]
pub(crate) fn test_places() -> &'static std::path::Path {
    static ROOT: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    ROOT.get_or_init(|| tempfile::tempdir().unwrap()).path()
}

/// L2: a data folder cannot be made by hand or from a path; only `fs_kernel_trusted_path::PrivateDataDir::prepare` makes one.
///
/// ```compile_fail,E0423
/// let _ = fs_kernel_trusted_path::PrivateDataDir(std::path::PathBuf::new());
/// ```
///
/// ```compile_fail,E0277
/// let _: fs_kernel_trusted_path::PrivateDataDir = std::path::PathBuf::new().into();
/// ```
///
/// ```compile_fail,E0308
/// let _ = fs_rpc::Start::new(std::path::PathBuf::from("/x"), fs_rpc::AllBots);
/// ```
/// NOTE: rustc on the stable channel does NOT check the error code of `compile_fail,E....` (only nightly does), so a typo in a
/// snippet below would still pass. The controls after them (the same call made RIGHT, which must compile) catch a typo in the
/// shared words, and the codes are the intended ones for a nightly run; the plan to pin them for good is a trybuild row
/// (open question to the advisors, CHECKLIST).
///
/// ```no_run
/// // Control: the way that works, and the same `Start::new` with it.
/// let dir = fs_kernel_trusted_path::PrivateDataDir::prepare(std::path::Path::new("/x"), &fs_rpc::host_folder_check()).unwrap();
/// let _ = fs_rpc::Start::new(dir, fs_rpc::AllBots);
/// ```
#[cfg(doc)]
const _PRIVATE_DATA_DIR_IS_NOT_MADE_BY_HAND: () = ();
