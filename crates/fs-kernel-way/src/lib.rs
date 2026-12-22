//! The way port: how a program is reached, and who is on the other end of a connection.
//!
//! Pattern: Facade (declarations). The traits are in `traits.rs`, the address value in `address.rs`, the way that has none in
//! `null.rs`, the caller in `caller.rs`. This crate holds NO operating-system code: the Unix socket and the Windows pipe
//! implement [`Way`] in their own crates (fs-os-unix, fs-os-windows), and the door (fs-rpc) takes a `&dyn Way`; nobody
//! depends on the door to implement a way. It needs only the two byte-stream traits of tokio, so it builds for wasm32.
//!
//! What the system measured on a connection (the pid, the accept moment, the program file of the peer) is set ONLY by the readers
//! of this crate (`peer_unix`, `peer_windows`): a way hands over a stream, never a fact. A crate outside cannot forge it:
//!
//! ```compile_fail,E0624
//! let _ = fs_kernel_way::Caller::new("1000", None).with_pid(Some(1));
//! ```
//!
//! ```compile_fail,E0624
//! let _ = fs_kernel_way::Caller::new("1000", None).with_peer_image(None);
//! ```
//!
//! The control: the public side of a caller works from outside, so the rows above fail for the private setter and for no other
//! reason.
//!
//! ```
//! let caller = fs_kernel_way::Caller::new("1000", None);
//! assert_eq!(caller.id(), "1000");
//! assert_eq!(caller.pid(), None);
//! ```

mod address;
mod caller;
mod null;
#[cfg(unix)]
mod peer_unix;
#[cfg(windows)]
mod peer_windows;
mod traits;

#[cfg(test)]
mod tests;

pub use address::WayAddress;
pub use caller::{Caller, CallerError, CallerSource};
pub use null::NullWay;
pub use traits::{Arrival, Link, Listener, Way};

#[cfg(windows)]
pub use peer_windows::{caller_of_client, caller_of_server};
