//! The kinds of problem of this crate that the contract's registry does not list.
//!
//! Pattern: Registry - one constant per kind, beside the contract's own (`fs_kernel_interfaces::module::kinds`).

use fs_kernel_interfaces::module::NamedKind;

/// 503: the read found only records the read right struck; read again later.
pub(crate) const READ_AGAIN: &NamedKind = &NamedKind::fixed("read-again", 503);
/// 503: the feed of the module is closed.
pub(crate) const FEED_CLOSED: &NamedKind = &NamedKind::fixed("feed-closed", 503);
