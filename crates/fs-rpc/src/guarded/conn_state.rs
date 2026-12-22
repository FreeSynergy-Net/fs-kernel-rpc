//! The state of one connection of a guarded module (see `conn.rs` for the server that uses it).
//!
//! Pattern: Value object - the fields one connection holds; nothing decides here.

use std::rc::Rc;
use std::sync::Arc;

use fs_kernel_interfaces::module::ModuleCore;
use fs_kernel_types::Clock;

use super::proofs::RecordForms;
use super::pull::BlobLimits;
use super::read_words::ReadKinds;
use super::seat::Seat;
use super::tree_cursors::TreeCursors;
use super::{Ports, WatchHub};

pub(super) struct Conn<M: ModuleCore> {
    pub(super) core: Rc<M>,
    pub(super) hub: Rc<WatchHub>,
    pub(super) clock: Arc<dyn Clock>,
    /// The seat of this connection, dropped with it. `None`: the connection has no known person; everything is refused
    /// (fail closed).
    pub(super) seat: Option<Rc<Seat>>,
    /// The ports (the permits of profiles and the conditions are asked through them).
    pub(super) ports: Rc<Ports>,
    /// The record forms of the module: its own read door for a `sees` parameter of an own kind. NOT the proof table.
    pub(super) forms: RecordForms,
    /// The places of the cursors of `tree`: ONE store for all links of the module.
    pub(super) cursors: Rc<TreeCursors>,
    /// The kinds whose read words the door answers, with their forms.
    pub(super) reads: ReadKinds,
    /// What one `invokeWithBlob` may pull; `None`: this door takes no bytes (refused `unsupported` before anything is read).
    pub(super) blob_limits: Option<BlobLimits>,
}
