//! A module in a program: what it is handed at its start, and the maker that builds it.
//!
//! Pattern: Facade (declarations); the pattern of the parts stands in their own files.

mod maker;
mod start;

pub use maker::{CatalogFile, Made, Maker, Redeemable};
pub use start::Start;
