//! The rights answer every module shares: only the owner, plus what a module adds.
//!
//! Pattern: Strategy (`RightsRules`) + Template Method - [`OwnerOnly`] is the parent, [`OwnerExtra`] the difference of a
//! module. This is only the ANSWER the door asks: `fs_rpc::Guarded` decides when it is asked and enforces it. A handler
//! never imports this crate.
//! Extends: `fs_kernel_interfaces::module::RightsRules`

#![forbid(unsafe_code)]

mod catalog;
mod code;
mod extra;
mod only;
mod owner;
mod published;
mod source;

pub use catalog::{OWNER_ONLY, RightsCatalog, RightsMaker, UnknownRights};
pub use code::{NO_CONNECTION, NOT_A_PERSON, NOT_THE_OWNER, READ_ONLY, RefusalCode};
pub use extra::{FieldRef, Nothing, OwnerExtra};
pub use only::{CommandSet, OnlyCommands};
pub use owner::OwnerOnly;
pub use published::{
    KeptRecord, KindSet, KindsBroken, PublishedRead, RecordKinds, check_record_kinds,
};
pub use source::InstallationOwner;
