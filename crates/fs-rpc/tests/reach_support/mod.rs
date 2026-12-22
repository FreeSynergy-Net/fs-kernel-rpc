#![allow(dead_code)]
//! The place of a test server: the OS way of the test platform and the address the test names.
//!
//! Pattern: Object Mother (one function; the tests name only a path).

use std::path::Path;

use std::sync::Arc;

#[cfg(unix)]
use fs_os_unix_way::UnixWay;
#[cfg(windows)]
use fs_rpc::WindowsWay;
use fs_rpc::{Reach, SharedWay};

/// The OS way of the test platform: a test type, built here and nowhere else.
pub fn os_way() -> SharedWay {
    #[cfg(unix)]
    {
        Arc::new(UnixWay)
    }
    #[cfg(windows)]
    {
        Arc::new(WindowsWay)
    }
}

/// The place at `path` (a socket file on Unix, a pipe name on Windows) on the OS way of the test platform.
///
/// # Panics
/// The way refuses the text (a test names a place that is no place).
#[must_use]
pub fn at(path: impl AsRef<Path>) -> Reach {
    Reach::named(os_way(), &path.as_ref().to_string_lossy())
}
