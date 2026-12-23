//! The generic client of a module service: the data the starter and other callers need to talk to ONE module service over fs-rpc,
//! with no forms, no window and no registry (the host calls through it).
//!
//! Pattern: Facade (declarations and re-exports only).

pub mod answer;
pub mod cold_wait;
pub mod level;
pub mod patience;
pub mod range;
pub mod reply;
pub mod run_key;
