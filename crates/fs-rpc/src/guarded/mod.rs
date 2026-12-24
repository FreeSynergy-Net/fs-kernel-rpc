//! Rights in the module (Stufe 4, part 2): the wrapper [`Guarded`] that asks the rules of a module BEFORE every change.
//! Pattern: Facade (declarations); the pattern of the parts stands in their own files.

mod ai;
mod ai_page;
#[cfg(test)]
mod ai_seat_read_tests;
#[cfg(test)]
mod ai_seat_support;
#[cfg(test)]
mod ai_seat_tests;
mod attested;
mod blob;
mod clears;
mod conditions;
mod conn;
mod conn_state;
mod empty_door;
mod exits;
mod filter_door;
#[cfg(test)]
#[path = "../../tests/guarded_support/mod.rs"]
pub(crate) mod guarded_support;
mod hub;
mod initiator;
#[cfg(test)]
mod initiator_tests;
mod narrow_wire;
mod neighbour;
#[cfg(test)]
mod neighbour_tests;
mod not_set_up_yet;
mod own_clears;
mod own_words;
mod owner_service;
mod ports;
mod proofs;
mod published;
mod pull;
#[cfg(test)]
mod read_link_seat_tests;
mod read_words;
mod reader;
mod reader_list;
mod reserved;
mod ruled;
mod run;
mod run_ids;
#[cfg(test)]
mod run_link_tests;
mod screen;
mod scrub;
mod seat;
mod seat_ai;
#[cfg(test)]
mod seat_only_tests;
mod seat_profiles;
#[cfg(test)]
mod seat_vault_tests;
mod shipped;
mod socket;
#[cfg(test)]
mod spend_free_tests;
#[cfg(test)]
mod stamp_tests;
mod steps;
mod tree;
mod tree_cursors;
mod tree_wire;
mod where_wire;
mod wire;
mod wire_read;
mod wrapper;
mod writes;

pub use ai::{
    AI_READER, AiName, AiOff, AiReaderProfile, AiSwitch, BadAiName, BadAllowLine, EveryFieldSecret,
    SecretMarks, StopKi, StopKiPulled,
};
pub use attested::Attested;
pub use conditions::{ABOUT_RUN, ABOUT_SENDER, Conditions};
pub use hub::WatchHub;
pub use neighbour::{NEIGHBOUR_READ, NeighbourMark, NeighbourRead};
pub use not_set_up_yet::{NotSetUpYet, Readiness};
pub use owner_service::OwnerService;
pub use ports::{
    ActorOfConnection, AllBots, FixedActor, FixedPerson, LocalPerson, NoPermits, OsUserIsPerson,
    PersonOfConnection, Ports, id_usable,
};
pub use proofs::{Linked, Redeemer};
pub use pull::{BlobLimits, DOOR_BLOB_MAX_BYTES, DOOR_BLOB_MAX_TIME};
pub use reader::Reader;
pub use reader_list::ReaderList;
pub use run::Run;
pub use run_ids::{RandomRunIds, RunIds};
pub use seat::Seat;
pub use seat_profiles::{BadSeatProfiles, SeatProfiles};
pub use shipped::{Shipped, ShippedProfiles};
pub use socket::{ReadsAt, socket_neighbours};
pub use steps::WHERE_MAX_EXAMINED;
pub use wrapper::{Guarded, RunDoor};

// The words of the wrapper are the contract's. The rules are asked `READ_COMMAND` per record of `page` (a refused record is
// struck out) and at `blob`, `READ_COMMAND` AND `WATCH_COMMAND` per listed or pushed change, `REVERT_COMMAND` at `revert` (the rules are not told
// the command of the change; the declaration is asked about it after them): a rule that lists commands needs these lines.
pub use fs_kernel_interfaces::module::{
    READ_COMMAND, REVERT_COMMAND, START_COMMAND, WATCH_COMMAND,
};
