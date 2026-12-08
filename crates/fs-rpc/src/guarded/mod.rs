//! Rights in the module (Stufe 4, part 2): the wrapper [`Guarded`] that asks the rules of a module BEFORE every change.
//! Pattern: Facade (declarations); the pattern of the parts stands in their own files.

mod blob;
mod conditions;
mod conn;
mod filter_door;
#[cfg(test)]
#[path = "../../tests/guarded_support/mod.rs"]
mod guarded_support;
mod hub;
mod own_words;
mod ports;
mod proofs;
mod run;
mod run_ids;
mod seat;
#[cfg(test)]
mod stamp_tests;
mod steps;
mod where_wire;
mod wire;
mod wire_read;
mod wrapper;

pub use conditions::{ABOUT_RUN, ABOUT_SENDER, Conditions};
pub use hub::WatchHub;
pub use ports::{
    ActorOfConnection, AllBots, FixedPerson, LocalPerson, NoPermits, OsUserIsPerson,
    PersonOfConnection, Ports, id_usable,
};
pub use proofs::{Linked, Redeemer};
pub use run::{Run, START_COMMAND};
pub use run_ids::{RandomRunIds, RunIds};
pub use seat::Seat;
pub use steps::WHERE_MAX_EXAMINED;
pub use where_wire::{WHERE_MAX_ARGS, WHERE_MAX_DEPTH, WHERE_MAX_NODES, WHERE_MAX_TEXT};
pub use wrapper::{Guarded, READ_COMMAND, REVERT_COMMAND, RunDoor, WATCH_COMMAND};
