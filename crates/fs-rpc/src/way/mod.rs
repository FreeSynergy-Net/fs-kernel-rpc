//! The way a program is reached: listen, accept, connect, and who is on the other end.
//!
//! Pattern: Facade (declarations). The traits are in `traits.rs`, the address value in `address.rs`, the way that has none in
//! `null.rs`. Work list item #6 (A2 M11): the OS ways (Unix socket, Windows pipe) implement [`Way`] where they sit today and
//! move to their own crates in #7; `Endpoint` goes in the step that makes the door take `&dyn Way` (the plan
//! `PLAN-rpc-way-port-2026-12-23.md`, commit b).

mod address;
mod null;
mod traits;

#[cfg(test)]
mod door_tests;
#[cfg(test)]
mod tests;

pub use address::WayAddress;
pub use null::NullWay;
pub use traits::{Arrival, Link, Listener, Way};

/// The way of THIS system, for the composition root: the Unix socket on Unix, the named pipe on Windows, the Null way elsewhere
/// (wasm32). The ONE `cfg` of the choice: it builds the new shape and nothing aliases the old one; #7 moves it into
/// fs-os-unix and fs-os-windows, and the roots register the ways (card in the CHECKLIST, removal at #7).
#[must_use]
pub fn system_way() -> std::rc::Rc<dyn Way> {
    #[cfg(any(unix, windows))]
    {
        std::rc::Rc::new(crate::transport::SystemWay)
    }
    #[cfg(not(any(unix, windows)))]
    {
        std::rc::Rc::new(NullWay)
    }
}
