//! Rights in the module (Stufe 4, part 2): the wrapper [`Guarded`] that asks the rules of a module BEFORE every change.
//! Pattern: Facade (declarations); the pattern of the parts stands in their own files.

mod blob;
mod conditions;
mod conn;
mod filterable;
mod hub;
mod ports;
mod run;
mod seat;
mod steps;
mod wire;
mod wrapper;

use wrapper::Clock;

pub use conditions::{ABOUT_RUN, ABOUT_SENDER, Conditions};
#[cfg(feature = "test-filterable")]
pub use filterable::Filterable;
#[cfg(not(feature = "test-filterable"))]
use filterable::Filterable;
pub use filterable::{WHERE_MAX_ARGS, WHERE_MAX_DEPTH, WHERE_MAX_NODES, WHERE_MAX_TEXT};
pub use hub::WatchHub;
pub use ports::{
    ActorOfConnection, AllBots, FixedPerson, LocalPerson, NoPermits, OsUserIsPerson,
    PersonOfConnection, Ports, id_usable,
};
pub use run::{Run, START_COMMAND};
pub use seat::Seat;
pub use wrapper::{Guarded, READ_COMMAND, REVERT_COMMAND, RunDoor, WATCH_COMMAND};
