//! The checked open and read of a file of a module folder (moved from fs-starter `registry/read.rs` `check`, `open_plain` and
//! `registry/verify.rs` `SystemPackaged::verify_file`, `same_file`). [`SystemPlaces::read`] is the whole of it for a system file:
//! no link and a size border, opened without following a link, the way to it is the system's ([`SystemPlaces::check`]), and the
//! open handle is the very file the path names (device and inode). A caller that reads a bundled (unchecked) file uses
//! [`plain_file`], [`open_plain`] and [`read_bounded`] without the place check.
//!
//! Pattern: Specification (checks over a path and an open handle; no state) + Value ([`FileRefusal`] names the border hit).

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::path::Path;

use crate::places::SystemPlaces;

/// Why a file is not read (one border each).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FileRefusal {
    /// The folder, a folder between it and the file, or the file is a link.
    Symlink,
    /// The file is bigger than the caller's border.
    TooLarge,
    /// It cannot be read (or the file does not lie in the folder).
    ReadFailed,
    /// The file is not the system's (see [`SystemPlaces::holds`]).
    NotSystem,
}

impl fmt::Display for FileRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Symlink => "symlink",
            Self::TooLarge => "too-large",
            Self::ReadFailed => "read-failed",
            Self::NotSystem => "not-system",
        })
    }
}

fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

/// Is there a plain file to read at `file`, inside `folder`? `Ok(false)`: no (`folder` is no folder, or there is no such file).
///
/// # Errors
/// A link anywhere from `folder` down to the file, a file over `max` bytes, a folder that cannot be read.
pub fn plain_file(folder: &Path, file: &Path, max: u64) -> Result<bool, FileRefusal> {
    if !file.starts_with(folder) {
        return Err(FileRefusal::ReadFailed);
    }
    let meta = fs::symlink_metadata(folder).map_err(|_| FileRefusal::ReadFailed)?;
    if meta.file_type().is_symlink() {
        return Err(FileRefusal::Symlink);
    }
    if !meta.is_dir() {
        return Ok(false);
    }
    let mut between = file.ancestors().skip(1).take_while(|p| *p != folder);
    if between.any(is_link) {
        return Err(FileRefusal::Symlink);
    }
    let Ok(m) = fs::symlink_metadata(file) else {
        return Ok(false);
    };
    if m.file_type().is_symlink() {
        return Err(FileRefusal::Symlink);
    }
    if !m.is_file() {
        return Ok(false);
    }
    if m.len() > max {
        return Err(FileRefusal::TooLarge);
    }
    Ok(true)
}

/// Open the file without following a link: on Unix `O_NOFOLLOW` makes the open itself fail if the last part was swapped for a link
/// after [`plain_file`]. On Windows `FILE_FLAG_OPEN_REPARSE_POINT` does the same: a symlink or junction is opened as the link itself
/// and not as its target; [`SystemPlaces::holds`] (refuses a link at the path) holds the rest.
///
/// # Errors
/// The system's error of the open.
pub fn open_plain(file: &Path) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let flags = rustix::fs::OFlags::NOFOLLOW.bits();
        options.custom_flags(i32::from_ne_bytes(flags.to_ne_bytes()));
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // `FILE_FLAG_OPEN_REPARSE_POINT` (winbase.h): open the link itself, never follow it.
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    options.open(file)
}

/// Read at most `max` bytes from the open file; one byte more is a refusal, so a file that grew after the check is not read without
/// a limit.
///
/// # Errors
/// [`FileRefusal::TooLarge`] or [`FileRefusal::ReadFailed`].
pub fn read_bounded(file: &File, max: u64) -> Result<Vec<u8>, FileRefusal> {
    let mut bytes = Vec::new();
    file.take(max.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|_| FileRefusal::ReadFailed)?;
    if bytes.len() as u64 > max {
        return Err(FileRefusal::TooLarge);
    }
    Ok(bytes)
}

/// Is the open `file` the one that `path` names at this moment (no link followed)? A link at `path` is refused first (the crate
/// `same-file` would follow it).
fn same_file(path: &Path, file: &File) -> bool {
    let plain = fs::symlink_metadata(path).is_ok_and(|m| !m.file_type().is_symlink());
    plain
        && file.try_clone().is_ok_and(|open| {
            match (
                same_file::Handle::from_file(open),
                same_file::Handle::from_path(path),
            ) {
                (Ok(a), Ok(b)) => a == b,
                _ => false,
            }
        })
}

impl SystemPlaces {
    /// Is the file that was really opened (`file`, found at `path`) the system's? The way to `path` passes [`Self::check`], and the
    /// open handle is the very file `path` names now, so a file swapped between the open and the check is not accepted.
    #[must_use]
    pub fn holds(&self, path: &Path, file: &File) -> bool {
        self.check(path).is_ok() && same_file(path, file)
    }

    /// The bytes of the system file `file` of the folder `folder`; `None` when there is no such file. The bytes come from the
    /// handle that passed [`Self::holds`].
    ///
    /// # Errors
    /// See [`FileRefusal`].
    pub fn read(
        &self,
        folder: &Path,
        file: &Path,
        max: u64,
    ) -> Result<Option<Vec<u8>>, FileRefusal> {
        if !plain_file(folder, file, max)? {
            return Ok(None);
        }
        let handle = open_plain(file).map_err(|_| FileRefusal::ReadFailed)?;
        if !self.holds(file, &handle) {
            return Err(FileRefusal::NotSystem);
        }
        read_bounded(&handle, max).map(Some)
    }
}
