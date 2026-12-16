//! The Windows side: who a process is (`sid`), the rights of a folder (`acl`), who is on the other end (`peer`, re-exported by `sid`), and the check of a part of a way (`check`).

pub mod acl;
pub(crate) mod check;
#[cfg(test)]
mod check_tests;
mod form;
#[cfg(test)]
mod form_tests;
mod peer;
mod peer_end;
#[cfg(test)]
mod peer_end_tests;
mod peer_process;
#[cfg(test)]
mod peer_process_tests;
pub mod sid;

pub use peer_end::{EndRefused, Ended, PeerExpectation};
pub use peer_process::PeerProcess;
