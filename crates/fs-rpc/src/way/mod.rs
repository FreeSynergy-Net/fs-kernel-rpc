//! How a program is reached: the place of a server and the way to it, as one value ([`Reach`]). The traits themselves (`Way`,
//! `Listener`, `Link`, the address, the Null way) are in the port crate `fs-kernel-way`; the OS ways implement them where they
//! sit today (`WindowsWay`) or in their own crate (`fs-os-unix-way`); the program or the shell root hands the way in.
//!
//! Pattern: Facade (declarations). Work list item #6/#7 (A2 M11), plan `PLAN-rpc-ways-move-2026-12-22.md` step 2.

mod reach;

#[cfg(test)]
mod door_tests;

pub use reach::{Reach, SharedWay};

/// The place at `path` on the OS way of the test platform (a socket file on Unix, a pipe name on Windows): a test type, never a
/// way the program picks.
///
/// # Panics
/// Never (the way takes any text; it refuses it when it listens or connects).
#[cfg(test)]
pub(crate) fn test_at(path: impl AsRef<std::path::Path>) -> Reach {
    #[cfg(unix)]
    let way: SharedWay = std::sync::Arc::new(fs_os_unix_way::UnixWay);
    #[cfg(windows)]
    let way: SharedWay = std::sync::Arc::new(crate::WindowsWay);
    Reach::named(way, &path.as_ref().to_string_lossy())
}
