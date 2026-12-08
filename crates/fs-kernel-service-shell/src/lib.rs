//! How every module service starts, written once. A module states [`ServiceStart`] (or, with doors of its own,
//! [`DoorStart`]); [`serve`] does the rest.
//!
//! Pattern: Facade (declarations).

#![deny(missing_docs)]
#![warn(clippy::pedantic)]

mod data;
mod doors;
mod name;
mod owner;
mod serve;
mod start;
mod switch;
mod words;

pub use data::DataDir;
pub use doors::DoorStart;
pub use name::ModuleName;
pub use owner::DeclarationFile;
pub use serve::serve;
pub use start::{About, ModuleService, ServiceStart};
pub use switch::Switch;
pub use words::Words;
