//! A private directory of this user on Unix, and the check of the folders above it.
//!
//! Pattern: Guard (two small rules of one border: a directory only this user may enter, and a path nobody else can swap anything
//! in). Shared by the data folder check and the socket directory of the Unix way, so neither copies the other and neither crate has
//! to depend on the other.

use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};

/// Creates a directory and the missing ones above it for this user alone (mode 0700), whatever the umask. An existing directory
/// is left as it is: whoever uses it checks it.
///
/// # Errors
/// The file system refuses.
pub fn create_private(dir: &Path) -> io::Result<()> {
    if dir.exists() {
        return Ok(());
    }
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
}

/// The first directory above `dir` that somebody else could swap something in: not this user's and not root's, or writable by
/// others without being sticky (like `/tmp`, where others cannot rename what is ours). `None`: every directory above is safe.
/// `dir` must be canonical, so a link in the path cannot hide one.
///
/// # Errors
/// A directory above cannot be looked at.
pub fn first_open_ancestor(dir: &Path) -> io::Result<Option<PathBuf>> {
    let me = rustix::process::geteuid().as_raw();
    for ancestor in dir.ancestors().skip(1) {
        let meta = std::fs::metadata(ancestor)?;
        let foreign = meta.uid() != me && meta.uid() != 0;
        if foreign || (meta.mode() & 0o022 != 0 && meta.mode() & 0o1000 == 0) {
            return Ok(Some(ancestor.to_path_buf()));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::{create_private, first_open_ancestor};

    #[test]
    fn a_created_directory_is_private_even_with_missing_parents() {
        let base = tempfile::tempdir().unwrap();
        let dir = base.path().join("a").join("b");
        create_private(&dir).unwrap();
        for d in [&dir, dir.parent().unwrap()] {
            assert_eq!(
                std::fs::metadata(d).unwrap().permissions().mode() & 0o777,
                0o700
            );
        }
        // An existing directory is not touched.
        create_private(&dir).unwrap();
    }

    #[test]
    fn an_ancestor_others_can_write_is_named_unless_it_is_sticky() {
        let base = tempfile::tempdir().unwrap();
        let open = base.path().join("open");
        let inner = open.join("inner");
        std::fs::create_dir_all(&inner).unwrap();
        std::fs::set_permissions(&open, PermissionsExt::from_mode(0o777)).unwrap();
        assert_eq!(first_open_ancestor(&inner).unwrap(), Some(open.clone()));
        // Sticky like /tmp: others cannot rename what is ours.
        std::fs::set_permissions(&open, PermissionsExt::from_mode(0o1777)).unwrap();
        assert_ne!(
            first_open_ancestor(&inner).unwrap().as_deref(),
            Some(open.as_path())
        );
        // A path whose ancestors are all this user's (the temp dir itself may be open on this machine, so test the inner part only).
        std::fs::set_permissions(&open, PermissionsExt::from_mode(0o700)).unwrap();
        let found = first_open_ancestor(&inner).unwrap();
        assert!(
            found.as_deref() != Some(open.as_path()) && found.as_deref() != Some(inner.as_path())
        );
    }
}
