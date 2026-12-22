//! The way of THIS system, chosen for the composition root. The traits themselves (`Way`, `Listener`, `Link`, the address, the Null
//! way) are in the port crate `fs-kernel-way`; the OS ways implement them where they sit today and move to their own crates in #7.
//!
//! Pattern: Facade (declarations). Work list item #6/#7 (A2 M11), plan `PLAN-rpc-ways-move-2026-12-22.md` step 0.

mod system;

#[cfg(test)]
mod door_tests;

pub use system::system_way;
