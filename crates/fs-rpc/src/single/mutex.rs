//! The gate of one start on Windows: a named mutex in the person's session, open to this user alone.
//!
//! Pattern: Adapter (the system's mutex to [`StartGate`]) + RAII ([`Held`] lets the mutex go when dropped). The name is in the
//! `Local\` namespace of the logon session, so another session of the same person has its own lock; the rights are one entry (this
//! user), so a process of another user is refused when it asks for the name (`ERROR_ACCESS_DENIED`, an error here: fail closed,
//! never "go on without the lock"). A mutex belongs to the thread that took it: the call of `ensure_single` runs on one `LocalSet`
//! thread from the first look to the last, so it is released where it was taken (the guard is not `Send`, so it cannot leave
//! the thread). A holder that died leaves the mutex "abandoned": the next starter owns it and goes on, because the lock carries
//! no data. Residual, named: a process of THIS user (not another) that holds the name for ever only delays a start until the
//! limit of the call; it gains nothing, because the pipe's own rights decide who is served.

use std::io;

use fs_trusted_path::windows::acl::{Descriptor, Inherit};
use windows_sys::Win32::Foundation::{
    CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::System::Threading::{
    CreateMutexExW, MUTEX_ALL_ACCESS, ReleaseMutex, WaitForSingleObject,
};

use super::session::{SessionName, StartGate};

/// The named mutex of the system. Pattern: Strategy object (the Windows kind of [`StartGate`]).
pub(super) struct NamedMutex;

/// The mutex while this start holds it: released and closed on drop. `*mut` inside keeps it on its thread.
pub(super) struct Held(HANDLE);

impl Drop for Held {
    fn drop(&mut self) {
        // Nothing to do if the system refuses: the handle is closed next, and a closed owner leaves the mutex abandoned, which
        // the next starter takes.
        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

impl StartGate for NamedMutex {
    type Held = Held;

    fn try_take(&self, name: &SessionName) -> io::Result<Option<Held>> {
        let descriptor = Descriptor::only_me(Inherit::None)?;
        let attributes = SECURITY_ATTRIBUTES {
            nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(0),
            lpSecurityDescriptor: descriptor.as_ptr(),
            bInheritHandle: 0,
        };
        let name = wide(name.as_str());
        // The descriptor outlives the call; the system copies it into a mutex it makes, and ignores it for one that exists.
        let handle =
            unsafe { CreateMutexExW(&raw const attributes, name.as_ptr(), 0, MUTEX_ALL_ACCESS) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        match unsafe { WaitForSingleObject(handle, 0) } {
            // Ours: free, or left behind by a holder that died (nothing is kept in it).
            WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Some(Held(handle))),
            WAIT_TIMEOUT => {
                unsafe { CloseHandle(handle) };
                Ok(None)
            }
            WAIT_FAILED => {
                let why = io::Error::last_os_error();
                unsafe { CloseHandle(handle) };
                Err(why)
            }
            other => {
                unsafe { CloseHandle(handle) };
                Err(io::Error::other(format!("the lock answered {other}")))
            }
        }
    }
}

#[cfg(test)]
#[path = "mutex_tests.rs"]
mod tests;
