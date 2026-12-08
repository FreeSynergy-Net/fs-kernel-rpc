//! How every module service starts, written once. A module states [`ServiceStart`]; [`serve`] does the rest.
//!
//! Pattern: Facade (declarations).

#![deny(missing_docs)]
#![warn(clippy::pedantic)]

mod data;
mod name;
mod serve;
mod start;
mod words;

pub use data::DataDir;
pub use name::ModuleName;
pub use serve::serve;
pub use start::{About, ServiceStart};
pub use words::Words;
