//! Rights in the module: the wrapper that asks the rules of a module BEFORE every change (Stufe 4, part 2).
//!
//! Pattern: Template Method as a wrapper (Decorator around `M`) + Factory per connection ([`PerConnection`]) - the order
//! declared -> check -> stamp -> change -> report stands ONCE here; a module delivers only reading, changing, taking back,
//! its declaration and its rules (`ModuleRead`, [`ModuleCore`], [`RightsRules`]) and cannot leave a step out, because only [`Guarded`] serves `FormSource` to the
//! caller. Deviation: not a Template Method in the strict sense (no base class; in Rust the wrapper is generic).
//!
//! WHO MAKES A RUN SEAT (card S34): only the program that holds the [`Run`] - with [`Guarded::connect_run`] for a connection it
//! makes itself, or with [`Guarded::door`], served on a listener that only the run can reach (every connection of that door is a
//! seat of that run). `bootstrap` of the module's public socket never makes one: nothing a caller sends says "I am a run".
//!
//! The `Context` of a connection is built ONCE in `connect` (which `bootstrap` calls) by [`Ports::seat`] from the connection ([`Caller`], [`ActorOfConnection`],
//! [`PersonOfConnection`]) and from nothing else: no call argument, no global, no "current user". `introduce` replaces
//! only `claimed` (history and undo), never a right. A connection without a known person is refused everything
//! (fail closed). A ruling is read only in `ruled::grant`, through `granted()`; a refusal reason or a hidden reason this code does not
//! know is a refusal or `noRight`. Everything runs in the `LocalSet` of the program (capnp-rpc).

use std::rc::Rc;

use capnp::capability::Client;
use capnp_rpc::new_client;
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::{ChangeRef, ModuleCore};

use super::attested::Attested;
use super::conn_state::Conn;
use super::proofs::Linked;
use super::proofs::Proofs;
use super::published::Published;
use super::pull::BlobLimits;
use super::read_words::ReadKinds;
use super::tree_cursors::TreeCursors;
use super::{Ports, Run, Seat, WatchHub};
use std::sync::Arc;

use crate::transport::PerConnection;
use fs_kernel_types::Clock;
use fs_kernel_way::Caller;

/// Pattern: Template Method as a wrapper + Factory per connection - serves `FormSource` for a module `M` (the level is the module's).
/// The `where` of `page` (level 3) is the wrapper's work: it is applied to the CUT page with the leaf makers of
/// [`ModuleRead::filters`](fs_kernel_interfaces::module::ModuleRead::filters); the module is never handed one.
pub struct Guarded<M: ModuleCore> {
    pub(super) core: Rc<M>,
    ports: Rc<Ports>,
    hub: Rc<WatchHub>,
    clock: Arc<dyn Clock>,
    /// The proofs of sight of the module: ONE table for all its links.
    pub(super) proofs: Rc<Proofs>,
    /// The cursors of the trees: ONE store for all links.
    cursors: Rc<TreeCursors>,
    /// What neighbours may read; nothing unless the maker says so.
    pub(super) published: Published,
    /// The kinds whose read words the door answers; none unless the maker says so.
    pub(super) reads: ReadKinds,
    /// What the host proved about the peer of EVERY connection this door serves (a door that serves one known peer, a link, or
    /// a program's own window); never read from a call. Nothing unless the host says so.
    attested: Option<Attested>,
    /// What one `invokeWithBlob` may pull; nothing unless the host says so (then the door takes no bytes).
    blob_limits: Option<BlobLimits>,
}

impl<M: ModuleCore> Guarded<M> {
    /// Wrap `core`; registers the one feed sink of the module (a change goes to every `watch` of every connection) and, BEFORE it, the
    /// one break sink (a lost or ended feed ends every `watch`, see [`WatchHub::end_all`]).
    ///
    /// # Panics
    /// Outside a `LocalSet`, if `ModuleCore::feed` of the module starts its pump with `tokio::task::spawn_local`: build the wrapper inside the
    /// `LocalSet` of the program.
    #[must_use]
    pub fn new(core: M, ports: Ports) -> Self {
        let clock = ports.clock.clone();
        let core = Rc::new(core);
        let hub = Rc::new(WatchHub::new());
        let (weak, sink_hub, sink_clock) = (Rc::downgrade(&core), hub.clone(), clock.clone());
        // The break sink first: a loss between the two registrations would be missed. It holds the hub only (no cycle with the module).
        let break_hub = hub.clone();
        core.on_feed_break(Box::new(move |loss| break_hub.end_all(loss)));
        // A weak reference: the module holds the sink, the sink must not hold the module (no cycle).
        core.feed(Box::new(move |change: &ChangeRef| {
            if let Some(core) = weak.upgrade() {
                sink_hub.publish(core.rules(), sink_clock.now(), change);
            }
        }));
        Self {
            core,
            ports: Rc::new(ports),
            hub,
            clock,
            proofs: Rc::default(),
            cursors: Rc::default(),
            published: Published::default(),
            reads: ReadKinds::default(),
            attested: None,
            blob_limits: None,
        }
    }

    /// The same door that takes the bytes of `invokeWithBlob`, one blob at a time inside `limits`. The limits are DOOR-WIDE: the host
    /// sets them from its own data (held to the floors of the door by [`BlobLimits::new`]); a tighter ceiling of one blob field is the
    /// module's to enforce when it reads `PulledBlob::size`. Without it the door answers `unsupported`.
    #[must_use]
    pub fn with_blob_limits(mut self, limits: BlobLimits) -> Self {
        self.blob_limits = Some(limits);
        self
    }

    /// The same door whose connections the HOST attests (EVERY connection of this door: never give a module attestation to a door
    /// that also serves a person's window) (`Guarded::bootstrap` sets `Context::of_program` or the module seat from
    /// it, never from `Claimed::program` or any argument of a call).
    #[must_use]
    pub fn with_attested(mut self, attested: Attested) -> Self {
        self.attested = Some(attested);
        self
    }

    /// [`new`](Self::new) with `clock` put into the ports ([`Ports::clock`]).
    ///
    /// # Panics
    /// As [`new`](Self::new).
    #[must_use]
    pub fn with_clock(core: M, mut ports: Ports, clock: Arc<dyn Clock>) -> Self {
        ports.clock = clock;
        Self::new(core, ports)
    }

    /// The wrapped module, for the tests inside this crate only: no program reaches the module past its wrapper.
    #[cfg(test)]
    pub(crate) fn core(&self) -> &Rc<M> {
        &self.core
    }

    /// The hub of the watchers (for a program that wants to count them or end them).
    #[must_use]
    pub fn hub(&self) -> &Rc<WatchHub> {
        &self.hub
    }

    /// The guarded `FormSource` of one connection (its `Context` built ONCE from `caller`), for a program that serves it next to its own
    /// contract ([`with_form_source`](crate::with_form_source)); `bootstrap` is this and nothing more.
    #[must_use]
    pub fn connect(&self, caller: &Caller) -> form_source::Client {
        self.open(caller, None)
    }

    /// Like [`connect`](Self::connect) for a connection that belongs to a RUN: its profile is put INTO the context here, once
    /// (`Context::run`, so the module sees it too), by whoever makes the connection (the receiving end), and never read from a
    /// call, the trail or the values of the caller. The connection cannot change it. All connections of one run share its budget.
    #[must_use]
    pub fn connect_run(&self, caller: &Caller, run: &Rc<Run>) -> form_source::Client {
        self.open(caller, Some(run.clone()))
    }

    /// The IN-PROCESS link of `run`, for the program that holds it: the seat is made from the run ALONE (its person, a BOT, its
    /// initiator, its profile and its ONE shared budget: the same `Rc<Run>`; the run mark of this run), with NO [`Caller`]: nobody
    /// names an identity, nothing measured stands in. It exists only here: it is not part of [`RunDoor`] or of any transport, so
    /// it is never served on a listener. A run that is ended ([`Run::end`]) gets a client that refuses everything, and a link
    /// that is open refuses every new call.
    #[must_use]
    pub fn connect_run_link(&self, run: &Rc<Run>) -> form_source::Client {
        self.connect_seat(self.run_link_seat(run))
    }

    /// Pattern: Adapter (of the run link) - the same in-process link as [`connect_run_link`](Self::connect_run_link), as the
    /// `Dispatch` of a program that holds no capnp client (the workflow runner): the SAME run seat, made by the same call, so the
    /// same checks, the ONE shared budget of the run and the same refusals. In-process only: it is not part of [`RunDoor`] or of
    /// any transport. A run that is ended ([`Run::end`]) gets a link that refuses everything, and a link that is open refuses
    /// every new call.
    #[must_use]
    pub fn run_link(&self, run: &Rc<Run>) -> Linked<M> {
        self.linked(self.run_link_seat(run))
    }

    /// THE one place the seat of a run link is asked for: both entries of the link call it. `None`: the run is ended.
    fn run_link_seat(&self, run: &Rc<Run>) -> Option<Rc<Seat>> {
        self.ports.run_link_seat(run).map(Rc::new)
    }

    /// The door of ONE run: serve it on a listener only that run can reach.
    #[must_use]
    pub fn door(&self, run: Rc<Run>) -> RunDoor<M> {
        RunDoor {
            of: Guarded {
                core: self.core.clone(),
                ports: self.ports.clone(),
                hub: self.hub.clone(),
                clock: self.clock.clone(),
                proofs: self.proofs.clone(),
                cursors: self.cursors.clone(),
                published: self.published.clone(),
                reads: self.reads.clone(),
                attested: self.attested.clone(),
                blob_limits: self.blob_limits,
            },
            run,
        }
    }

    /// The ports (to make a seat, to ask [`Ports::clears`] at a module's own contract, to start a run).
    #[must_use]
    pub fn ports(&self) -> &Rc<Ports> {
        &self.ports
    }

    /// The `FormSource` for a seat that exists already: a program that serves its own contract on the SAME connection makes
    /// the seat once ([`Ports::seat`]) and gives it to both doors, so the connection is one. `None`: refused everything.
    #[must_use]
    pub fn connect_seat(&self, seat: Option<Rc<Seat>>) -> form_source::Client {
        new_client(self.conn(seat))
    }

    /// One connection of this module, for the socket server and for the linked link.
    pub(super) fn conn(&self, seat: Option<Rc<Seat>>) -> Conn<M> {
        Conn {
            core: self.core.clone(),
            hub: self.hub.clone(),
            clock: self.clock.clone(),
            seat,
            ports: self.ports.clone(),
            forms: self.proofs.forms.clone(),
            cursors: self.cursors.clone(),
            reads: self.reads.clone(),
            blob_limits: self.blob_limits,
        }
    }

    fn open(&self, caller: &Caller, run: Option<Rc<Run>>) -> form_source::Client {
        let seat = self.ports.seat_attested(caller, run, self.attested.clone());
        self.connect_seat(seat.map(Rc::new))
    }

    /// The seat of the WINDOW of the program ([`Composition::with_window_attested`](crate::linked::Composition)): `attested` stands
    /// in place of the attestation of the door for this ONE connection; the door itself keeps its own.
    pub(crate) fn window_seat(&self, caller: &Caller, attested: Attested) -> Option<Seat> {
        self.ports.seat_attested(caller, None, Some(attested))
    }

    /// The connection of the WINDOW of the program, over [`window_seat`](Self::window_seat).
    pub(crate) fn connect_window(
        &self,
        caller: &Caller,
        attested: Attested,
    ) -> form_source::Client {
        let seat = self.window_seat(caller, attested);
        self.connect_seat(seat.map(Rc::new))
    }
}

/// Pattern: Factory per connection - every connection of this door is a seat of one run.
pub struct RunDoor<M: ModuleCore> {
    of: Guarded<M>,
    run: Rc<Run>,
}

impl<M: ModuleCore> PerConnection for RunDoor<M> {
    fn bootstrap(&mut self, caller: &Caller) -> Client {
        self.of.connect_run(caller, &self.run).client
    }
}

impl<M: ModuleCore> PerConnection for Guarded<M> {
    fn bootstrap(&mut self, caller: &Caller) -> Client {
        self.connect(caller).client
    }
}
