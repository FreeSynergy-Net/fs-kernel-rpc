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
//! let _ = fs_kernel_way::Caller::in_process().with_pid(Some(1));
//! ```
//!
//! ```compile_fail,E0624
//! let _ = fs_kernel_way::Caller::in_process().with_peer_image(None);
//! ```
//!
//! Nor can a crate outside make a caller up: `Caller::new` is private (a caller comes from a reader of this crate, or from
//! `made_up` behind the feature `fake`, for tests):
//!
//! ```compile_fail,E0624
//! let _ = fs_kernel_way::Caller::new("0", None);
//! ```
//!
//! A caller has no `Default` (an anonymous caller must not exist):
//!
//! ```compile_fail,E0277
//! fn needs<T: Default>() {}
//! needs::<fs_kernel_way::Caller>();
//! ```
//!
//! An outside reader of a caller (a rule, a vault) uses the public getters (`id`, `name`, `pid`, `peer_image`, `connected_at`); the
//! `compile_fail` row on `Caller::new` is the whole proof that construction is closed, so there is no `Deserialize` and no wire form to
//! test.
//!
//! The control: the public side of a caller works from outside, so the rows above fail for the private function and for no other
//! reason.
//!
//! ```
//! let caller = fs_kernel_way::Caller::in_process();
//! assert_eq!(caller.id(), fs_kernel_way::IN_PROCESS);
//! assert_eq!(caller.pid(), None);
//! ```

mod address;
mod caller;
mod companion;
mod instances;
mod null;
#[cfg(not(any(unix, windows)))]
mod peer_other;
#[cfg(unix)]
mod peer_unix;
#[cfg(windows)]
mod peer_windows;
mod stop_signal;
mod traits;

#[cfg(test)]
mod tests;

pub use address::WayAddress;
pub use caller::{Caller, CallerError, CallerSource, IN_PROCESS};
pub use companion::CompanionPart;
pub use instances::{EndRefused, ExpectedProgram, Instance, Instances, NullInstances};
pub use null::NullWay;
pub use stop_signal::{NoStopSignal, StopSignal};
pub use traits::{Arrival, Link, Listener, Way};

#[cfg(unix)]
pub use peer_unix::own_caller;
#[cfg(windows)]
pub use peer_windows::{caller_of_client, caller_of_server, own_caller};

#[cfg(not(any(unix, windows)))]
pub use peer_other::own_caller;
