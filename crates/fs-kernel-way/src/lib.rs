//! The way port: how a program is reached, and who is on the other end of a connection.
//!
//! Pattern: Facade (declarations). The traits are in `traits.rs`, the address value in `address.rs`, the way that has none in
//! `null.rs`, the caller in `caller.rs`. This crate holds NO operating-system code: the Unix socket and the Windows pipe
//! implement [`Way`] in their own crates (fs-os-unix, fs-os-windows), and the door (fs-rpc) takes a `&dyn Way`; nobody
//! depends on the door to implement a way. It needs only the two byte-stream traits of tokio, so it builds for wasm32.

mod address;
mod caller;
mod null;
mod traits;

#[cfg(test)]
mod tests;

pub use address::WayAddress;
pub use caller::{Caller, CallerError, CallerSource};
pub use null::NullWay;
pub use traits::{Arrival, Link, Listener, Way};
