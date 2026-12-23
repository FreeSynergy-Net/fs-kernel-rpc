//! How every module service starts, written once. A module states [`ServiceStart`] (or, with doors of its own,
//! [`DoorStart`]); [`serve`] does the rest.
//!
//! Pattern: Facade (declarations).

#![deny(missing_docs)]
#![warn(clippy::pedantic)]

mod ask_every;
mod doors;
mod edge;
mod kept_me;
#[cfg(feature = "kit")]
pub mod kit;
mod log;
mod name;
mod options;
mod owner;
mod owner_watch;
mod person_owner;
mod serve;
mod serve_late;
mod start;
mod started;
mod switch;
mod words;

pub use ask_every::{AskEvery, AskEveryProblem};
pub use doors::DoorStart;
pub use edge::edge_way;
pub use name::ModuleName;
pub use options::{
    FACET_FLAG, LOCAL_OWNER, ServerOptions, default_data_dir, facet_from_args, parse_facet,
};
pub use owner::DeclarationFile;
pub use person_owner::{InstalledOwner, PersonServiceOwner, installation_source, service_program};
pub use serve::serve;
pub use serve_late::serve_late;
pub use start::{About, ModuleService, ServiceStart};
pub use switch::Switch;
pub use words::Words;
