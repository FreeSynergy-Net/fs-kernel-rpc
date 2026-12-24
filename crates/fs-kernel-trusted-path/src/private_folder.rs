//! The data folder of a program: private to its user, corrected if it was made too open, never taken from somebody else.
//!
//! Pattern: Policy + Guard — [`decide`] is a pure rule over the facts of a folder ([`Meta`]), so every case is tested with made-up
//! facts; [`PrivateDataDir::prepare`] asks a [`PrivateFolderCheck`] (the OS part: it looks at a real folder through a file descriptor, Unix, or sets the ACL, Windows) and wraps only what that check answered. Up to v0.0.2 a
//! folder that others could read was refused, and a window that made the folder with the default mode (0755 by the usual umask)
//! before its server ran stopped the program. Now a folder of this user that is too open loses the group and other bits
//! (nothing is ever added); a folder of somebody else, a symbolic link or a file is refused; so is one below a directory that
//! others could swap. The error is typed ([`DataDirError`]): code `data-dir-not-private` with the parameter `cause` (ADR 0057),
//! the path is added by the program (`RpcError::with_text` of `fs-rpc`).
//!
//! The code of `fs-rpc` before 0.18.0 (rpc split, step S4/P7a; `fs-rpc` takes it from here once this version is on the registry): this crate is below the door, so the door and the shell take the TYPE and
//! cannot be handed an unchecked path. The OS half is the `unsafe` port [`PrivateFolderCheck`] (an implementation is a signed promise
//! that it really looked at the folder; a safe `impl` does not compile); the OS crate implements it, the root wires it.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

/// Pattern: Value Object - a data folder that went through the private-folder check. Only [`prepare`](Self::prepare) makes one,
/// so holding one means the folder is private to this user and the path is the checked, canonical one (A2 M8: the door and the
/// shell take this type, never a `Path`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrivateDataDir(PathBuf);

impl PrivateDataDir {
    /// Create the data directory for this user alone. A folder of this user that others can reach loses those rights (nothing is
    /// ever added); a folder of somebody else, a symbolic link, a file, or one below a directory that others could swap is
    /// refused. The OS part is `check` (the one wired at the root, never chosen from data).
    ///
    /// # Errors
    /// [`DataDirError`]: not private (code `data-dir-not-private` with the cause), or the file system refuses. It converts into
    /// `io::Error` (`PermissionDenied` when not private), so `?` in a function that answers one still works.
    pub fn prepare(dir: &Path, check: &dyn PrivateFolderCheck) -> Result<Self, DataDirError> {
        check.prepare(dir).map(Self)
    }

    /// The canonical path that was checked.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for PrivateDataDir {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

/// The OS half of the private-folder check (port). Implemented by the OS crate of the family (Unix: open by descriptor, owner and
/// mode, the folders above; Windows: the ACL), wired at the root; this crate holds only the rule ([`decide`]) and the type.
///
/// The trait is `unsafe` ON PURPOSE: [`PrivateDataDir::prepare`] wraps whatever the check answers as "private", so a check that
/// answers yes for any path would make the checked type from an unchecked path (A2 M8, A4 R4). An `unsafe impl` is the signed
/// promise that the implementation really looked at the folder; a safe `impl` does not compile:
///
/// ```compile_fail,E0200
/// use std::path::{Path, PathBuf};
/// use fs_kernel_trusted_path::{DataDirError, PrivateFolderCheck};
///
/// struct AlwaysYes;
/// impl PrivateFolderCheck for AlwaysYes {
///     fn prepare(&self, dir: &Path) -> Result<PathBuf, DataDirError> {
///         Ok(dir.to_path_buf())
///     }
/// }
/// ```
///
/// In a release tree the only implementations are the OS ones; the scan row `tests/private_folder_impls.rs` of this crate lists them.
///
/// # Safety
/// `prepare` must answer a path only after it has made the folder private to this user alone by the rules of [`decide`] (opened by
/// descriptor on Unix, the ACL on Windows), and must refuse every other case.
pub unsafe trait PrivateFolderCheck {
    /// Make `dir` private to this user alone (made if missing) and answer its canonical path.
    ///
    /// # Errors
    /// [`DataDirError`]: not private, or the file system refuses.
    fn prepare(&self, dir: &Path) -> Result<PathBuf, DataDirError>;
}

/// Why a data folder is not private. The token is the parameter `cause`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DataDirCause {
    /// The folder belongs to another user.
    ForeignOwner,
    /// Others can reach the folder and the correction did not hold (a file system without modes, or an ACL).
    Mode,
    /// The path itself is a symbolic link.
    Symlink,
    /// A folder above it can be changed by others, so a path component could be swapped.
    Ancestor,
    /// The path is not a folder.
    NotDirectory,
}

impl DataDirCause {
    /// The stable token (`foreign-owner`, `mode`, `symlink`, `ancestor`, `not-directory`).
    #[must_use]
    pub const fn token(self) -> &'static str {
        match self {
            Self::ForeignOwner => "foreign-owner",
            Self::Mode => "mode",
            Self::Symlink => "symlink",
            Self::Ancestor => "ancestor",
            Self::NotDirectory => "not-directory",
        }
    }
}

/// The data folder cannot be used.
#[derive(Debug)]
#[non_exhaustive]
pub enum DataDirError {
    /// The folder is not private to this user, and was not made so.
    NotPrivate {
        /// Why.
        cause: DataDirCause,
        /// The folder that is the problem (for `Ancestor`, the folder above).
        path: PathBuf,
    },
    /// The file system refused (make, look at, change).
    Io(io::Error),
}

impl DataDirError {
    /// The cause, if the folder is not private.
    #[must_use]
    pub fn cause(&self) -> Option<DataDirCause> {
        match self {
            Self::NotPrivate { cause, .. } => Some(*cause),
            Self::Io(_) => None,
        }
    }

    /// The `io::ErrorKind` this error had as an `io::Error` up to v0.0.2: `PermissionDenied` when not private.
    #[must_use]
    pub fn kind(&self) -> io::ErrorKind {
        match self {
            Self::NotPrivate { .. } => io::ErrorKind::PermissionDenied,
            Self::Io(e) => e.kind(),
        }
    }
}

impl fmt::Display for DataDirError {
    /// An English text for logs; a window shows the typed error of the door (`RpcError` of `fs-rpc`) instead.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotPrivate { cause, path } => write!(
                f,
                "{} must belong to this user alone ({})",
                path.display(),
                cause.token()
            ),
            Self::Io(e) => write!(f, "data folder: {e}"),
        }
    }
}

impl std::error::Error for DataDirError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::NotPrivate { .. } => None,
        }
    }
}

impl From<io::Error> for DataDirError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<DataDirError> for io::Error {
    /// For a caller that still wants an `io::Error` (`?` in a function that answers one): the kind stays.
    fn from(e: DataDirError) -> Self {
        match e {
            DataDirError::Io(io) => io,
            other => Self::new(other.kind(), other.to_string()),
        }
    }
}

/// The facts about a folder that the rule needs (Unix: Windows has no modes, its folder is protected by an ACL).
#[cfg(unix)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Meta {
    /// It is a directory.
    pub is_dir: bool,
    /// The path itself is a symbolic link.
    pub is_symlink: bool,
    /// The user id of the owner.
    pub uid: u32,
    /// The mode bits (only the lowest twelve are looked at).
    pub mode: u32,
}

/// What to do with a folder.
#[cfg(unix)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Leave it: it is private already.
    Keep,
    /// Take bits away: the new mode (never more than the old one).
    Tighten(u32),
    /// Refuse it.
    Refuse(DataDirCause),
}

/// The rule: only a folder of `me` that is no link is changed, and only by taking the group and other bits away.
#[cfg(unix)]
#[must_use]
pub fn decide(meta: &Meta, me: u32) -> Action {
    if meta.is_symlink {
        Action::Refuse(DataDirCause::Symlink)
    } else if !meta.is_dir {
        Action::Refuse(DataDirCause::NotDirectory)
    } else if meta.uid != me {
        Action::Refuse(DataDirCause::ForeignOwner)
    } else if meta.mode & 0o077 != 0 {
        Action::Tighten(meta.mode & 0o700)
    } else {
        Action::Keep
    }
}

#[cfg(all(test, unix))]
#[path = "private_folder_tests.rs"]
mod tests;
