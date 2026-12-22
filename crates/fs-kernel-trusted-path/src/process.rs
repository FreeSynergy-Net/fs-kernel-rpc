//! The portable values of "which process is on the other end": its id (information only) and its program file, plus the one
//! rule for reading a path of unknown length out of the system. The Windows object that holds the process itself is
//! `windows::PeerProcess`.
//!
//! A process id is INFORMATION, never identity: it can be reused the moment the process ends. Whoever judges a peer must keep
//! the handle (see `windows::PeerProcess`), never the number.
//!
//! Pattern: Value object ([`ProcessId`], [`ImagePath`]) - equal by what they hold, never changed after the system made them.

use std::io;
use std::path::{Path, PathBuf};

/// The id of a process, as the system measured it on a connection. Information for a log or a message; never a way to find the
/// process again (the number may belong to somebody else by then).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProcessId(u32);

impl ProcessId {
    /// The id the system reported; `None` for 0 (no process: "nothing measured").
    #[must_use]
    pub fn new(raw: u32) -> Option<Self> {
        (raw != 0).then_some(Self(raw))
    }

    /// The number, for display only.
    #[must_use]
    pub fn number(self) -> u32 {
        self.0
    }
}

impl std::fmt::Display for ProcessId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// The program file of a process (the full image path, as the system reports it, never what the process says about itself).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImagePath(PathBuf);

impl ImagePath {
    /// The path from the system's UTF-16 text.
    ///
    /// # Errors
    /// The text is empty or holds a NUL: the system did not name a file.
    pub fn from_wide(text: &[u16]) -> io::Result<Self> {
        if text.is_empty() || text.contains(&0) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "the system named no program file",
            ));
        }
        Ok(Self(from_wide_path(text)))
    }

    /// The path as the caller names it (a program file it expects). The same rule as for the system's text: not empty.
    ///
    /// # Errors
    /// The path is empty: it names no program file.
    pub fn from_path(path: &Path) -> io::Result<Self> {
        if path.as_os_str().is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "no program file named",
            ));
        }
        Ok(Self(path.to_owned()))
    }

    /// Is this the same program file? Windows file names do not tell upper from lower case, so there the text is compared
    /// without regard to case; elsewhere exactly. (Only the text is compared; the system reported both, nobody typed them.)
    #[must_use]
    pub fn is_same_file_as(&self, other: &ImagePath) -> bool {
        #[cfg(windows)]
        {
            self.0.to_string_lossy().to_lowercase() == other.0.to_string_lossy().to_lowercase()
        }
        #[cfg(not(windows))]
        {
            self.0 == other.0
        }
    }

    /// The path.
    #[must_use]
    pub fn as_path(&self) -> &Path {
        &self.0
    }
}

#[cfg(windows)]
fn from_wide_path(text: &[u16]) -> PathBuf {
    use std::os::windows::ffi::OsStringExt;
    PathBuf::from(std::ffi::OsString::from_wide(text))
}

#[cfg(not(windows))]
fn from_wide_path(text: &[u16]) -> PathBuf {
    PathBuf::from(String::from_utf16_lossy(text))
}

/// What one try of the system call said.
#[cfg(any(windows, test))]
#[derive(Debug)]
pub(crate) enum Fill {
    /// This many `u16` of the buffer hold the text.
    Done(usize),
    /// The buffer is too small: try a longer one.
    TooSmall,
    /// The call failed for another reason.
    Failed(io::Error),
}

/// First buffer length and the longest one tried (the longest path of the system is 32 767 characters).
#[cfg(any(windows, test))]
pub(crate) const START_LEN: usize = 260;
#[cfg(any(windows, test))]
pub(crate) const LONGEST: usize = 32_768;

/// Ask `fill` with a longer buffer each time it says "too small", up to the longest path of the system. One rule for every
/// "text of unknown length" call.
#[cfg(any(windows, test))]
pub(crate) fn fill_growing(mut fill: impl FnMut(&mut [u16]) -> Fill) -> io::Result<Vec<u16>> {
    let mut len = START_LEN;
    loop {
        let mut buffer = vec![0_u16; len];
        match fill(&mut buffer) {
            Fill::Done(n) if n <= buffer.len() => {
                buffer.truncate(n);
                return Ok(buffer);
            }
            Fill::Done(_) => {
                return Err(io::Error::other(
                    "the system reported a text longer than its buffer",
                ));
            }
            Fill::Failed(e) => return Err(e),
            Fill::TooSmall if len >= LONGEST => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "path longer than the system allows",
                ));
            }
            Fill::TooSmall => len = (len * 2).min(LONGEST),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_named_program_file_is_never_empty_and_is_compared_by_its_text() {
        use super::ImagePath;
        use std::path::Path;
        assert!(ImagePath::from_path(Path::new("")).is_err());
        let a = ImagePath::from_path(Path::new("/opt/fs/service")).unwrap();
        assert!(a.is_same_file_as(&ImagePath::from_path(Path::new("/opt/fs/service")).unwrap()));
        assert!(!a.is_same_file_as(&ImagePath::from_path(Path::new("/opt/fs/other")).unwrap()));
    }

    use super::*;

    #[test]
    fn zero_is_no_process() {
        assert_eq!(ProcessId::new(0), None);
        assert_eq!(ProcessId::new(7).map(ProcessId::number), Some(7));
        assert_eq!(ProcessId::new(7).unwrap().to_string(), "7");
    }

    #[test]
    fn an_image_path_is_never_empty_or_broken() {
        assert!(ImagePath::from_wide(&[]).is_err());
        assert!(ImagePath::from_wide(&[0x61, 0, 0x62]).is_err());
        let ok = ImagePath::from_wide(&"a/b.exe".encode_utf16().collect::<Vec<_>>()).unwrap();
        assert_eq!(ok.as_path(), Path::new("a/b.exe"));
    }

    #[test]
    fn the_buffer_grows_until_the_text_fits() {
        let text: Vec<u16> = "x".repeat(700).encode_utf16().collect();
        let mut tries = 0;
        let got = fill_growing(|buf| {
            tries += 1;
            if buf.len() < text.len() {
                return Fill::TooSmall;
            }
            buf[..text.len()].copy_from_slice(&text);
            Fill::Done(text.len())
        })
        .unwrap();
        assert_eq!(got, text);
        assert_eq!(tries, 3); // 260, 520, 1040
    }

    #[test]
    fn a_path_longer_than_the_system_allows_is_an_error_not_a_loop() {
        let mut tries = 0;
        let r = fill_growing(|_| {
            tries += 1;
            Fill::TooSmall
        });
        assert!(r.is_err());
        assert!(tries <= 10);
    }

    #[test]
    fn another_failure_is_passed_on_and_a_liar_is_refused() {
        let e = fill_growing(|_| Fill::Failed(io::Error::from(io::ErrorKind::PermissionDenied)))
            .unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::PermissionDenied);
        assert!(fill_growing(|b| Fill::Done(b.len() + 1)).is_err());
    }
}
