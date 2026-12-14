//! A module in a program: what it is handed at its start, the maker that builds it, and several modules held on one thread.
//!
//! Pattern: Facade (declarations); the pattern of the parts stands in their own files.

mod composition;
mod hold;
mod maker;
mod start;

pub use composition::Composition;
pub use hold::hold_linked;
pub use maker::{CatalogFile, Made, Maker, OwnerNeed, Readable, Redeemable};
pub use start::Start;
