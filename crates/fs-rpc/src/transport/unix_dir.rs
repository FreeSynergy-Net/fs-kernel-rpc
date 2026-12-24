//! The data folder on Unix: private to its user, corrected if it was open, with the folders above it checked.
//!
//! Pattern: Guard (the rule itself is `datadir::decide`; this applies it to a real folder through its descriptor).

use std::fs::File;
use std::io;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

use fs_kernel_trusted_path::{create_private, first_open_ancestor};

use fs_kernel_trusted_path::{Action, DataDirCause, DataDirError, Meta, decide};

/// Nobody else may be able to swap anything up the path: each directory above is this user's or
/// root's, and only its owner writes there, or it is sticky like `/tmp`, where others cannot rename
/// what is ours. `dir` must be canonical, so a symlink in the path cannot hide one.
pub(super) fn check_ancestors(dir: &Path) -> Result<(), DataDirError> {
    match first_open_ancestor(dir)? {
        Some(path) => Err(DataDirError::NotPrivate {
            cause: DataDirCause::Ancestor,
            path,
        }),
        None => Ok(()),
    }
}

/// What `prepare_private` looks at and changes of the opened folder (a file system that ignores `chmod` is a double in the tests).
trait Folder {
    fn facts(&self) -> io::Result<Meta>;
    fn set_mode(&self, mode: u32) -> io::Result<()>;
}

impl Folder for File {
    fn facts(&self) -> io::Result<Meta> {
        let m = self.metadata()?;
        Ok(Meta {
            is_dir: m.is_dir(),
            is_symlink: false,
            uid: m.uid(),
            mode: m.mode() & 0o7777,
        })
    }

    fn set_mode(&self, mode: u32) -> io::Result<()> {
        self.set_permissions(PermissionsExt::from_mode(mode))
    }
}

/// Take the bits away and READ the mode again: a file system that ignores `chmod` must not pass as private. The inner `Err` is the
/// refusal (`Mode`), the outer one an I/O failure.
fn tighten(folder: &impl Folder, mode: u32) -> io::Result<Result<(), DataDirCause>> {
    folder.set_mode(mode)?;
    Ok(if folder.facts()?.mode & 0o077 != 0 {
        Err(DataDirCause::Mode)
    } else {
        Ok(())
    })
}

/// Make the data folder private to this user and answer the canonical path. A folder of this user that is too open is
/// corrected through its descriptor (bits are only taken away); a link, a file or somebody else's folder is refused.
pub(super) fn prepare_private(dir: &Path) -> Result<PathBuf, DataDirError> {
    let refused = |cause| DataDirError::NotPrivate {
        cause,
        path: dir.to_path_buf(),
    };
    if std::fs::symlink_metadata(dir).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(refused(DataDirCause::Symlink));
    }
    create_private(dir)?;
    let dir = dir.canonicalize()?;
    let me = rustix::process::geteuid().as_raw();
    // The folder itself, opened once: what is looked at and what is changed cannot be swapped in between.
    let file = File::open(&dir)?;
    let refused = |cause| DataDirError::NotPrivate {
        cause,
        path: dir.clone(),
    };
    match decide(&file.facts()?, me) {
        Action::Keep => {}
        Action::Refuse(cause) => return Err(refused(cause)),
        Action::Tighten(mode) => tighten(&file, mode)?.map_err(refused)?,
    }
    check_ancestors(&dir)?;
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::{Folder, tighten};
    use fs_kernel_trusted_path::{DataDirCause, Meta};
    use std::cell::Cell;
    use std::io;

    /// A folder whose file system ignores `chmod` (or keeps the group bits): the mode after the change is `after`.
    struct Stubborn {
        mode: Cell<u32>,
        keeps: bool,
    }

    impl Folder for Stubborn {
        fn facts(&self) -> io::Result<Meta> {
            Ok(Meta {
                is_dir: true,
                is_symlink: false,
                uid: 0,
                mode: self.mode.get(),
            })
        }
        fn set_mode(&self, mode: u32) -> io::Result<()> {
            if !self.keeps {
                self.mode.set(mode);
            }
            Ok(())
        }
    }

    #[test]
    fn a_file_system_that_ignores_chmod_is_refused_with_mode() {
        let folder = Stubborn {
            mode: Cell::new(0o770),
            keeps: true,
        };
        assert_eq!(
            tighten(&folder, 0o700).expect("io"),
            Err(DataDirCause::Mode)
        );
    }

    #[test]
    fn a_folder_that_took_the_mode_passes() {
        let folder = Stubborn {
            mode: Cell::new(0o770),
            keeps: false,
        };
        assert_eq!(tighten(&folder, 0o700).expect("io"), Ok(()));
    }
}
