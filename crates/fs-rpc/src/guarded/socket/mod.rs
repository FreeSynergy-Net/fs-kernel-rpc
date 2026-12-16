//! The read link of a module that runs as its own process: the socket twin of [`Reader`](super::Reader).
//!
//! Pattern: Protection Proxy (declarations).
//!
//! SECURITY: until step 2 (CHECKLIST.md, a gate of V1) this link READS ON THE PERSON'S SEAT: over a socket the neighbour
//! sees the same OS user. So it offers `page` and `tree` of the declared kinds only, the raw client never leaves it, and
//! only the pairs of `data/socket_links.toml` get one.

mod decode;
mod dial;
mod encode;
mod link;
mod neighbours;
mod pairs;
mod reads_at;
#[cfg(test)]
mod test_shelf;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_live;

pub use neighbours::socket_neighbours;
pub use reads_at::ReadsAt;
