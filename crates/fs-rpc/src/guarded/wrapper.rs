//! Rights in the module: the wrapper that asks the rules of a module BEFORE every change (Stufe 4, part 2).
//!
//! Pattern: Template Method as a wrapper (Decorator around `M`) + Factory per connection ([`PerConnection`]) - the order
//! check -> change -> report stands ONCE here; a module delivers only reading, changing, taking back and its rules
//! ([`ModuleCore`], [`RightsRules`]) and cannot leave a step out, because only [`Guarded`] serves `FormSource` to the
//! caller. Deviation: not a Template Method in the strict sense (no base class; in Rust the wrapper is generic).
//!
//! WHO MAKES A RUN SEAT (card S34): only the program that holds the [`Run`] - with [`Guarded::connect_run`] for a connection it
//! makes itself, or with [`Guarded::door`], served on a listener that only the run can reach (every connection of that door is a
//! seat of that run). `bootstrap` of the module's public socket never makes one: nothing a caller sends says "I am a run".
//!
//! The `Context` of a connection is built ONCE in `connect` (which `bootstrap` calls) by [`Ports::seat`] from the connection ([`Caller`], [`ActorOfConnection`],
//! [`PersonOfConnection`]) and from nothing else: no call argument, no global, no "current user". `introduce` replaces
//! only `claimed` (history and undo), never a right. A connection without a known person is refused everything
//! (fail closed). A verdict is read only through `is_allowed()`; a refusal reason or a hidden reason this code does not
//! know is a refusal or `noRight`. Everything runs in the `LocalSet` of the program (capnp-rpc).

use std::rc::Rc;

use capnp::capability::Client;
use capnp_rpc::new_client;
use fs_interfaces::formsource_capnp::form_source;
use fs_interfaces::module::{ChangeRef, ModuleCore};
use fs_types::Utc;

use super::conn::Conn;
use super::{Filterable, Ports, Run, Seat, WatchHub};
use crate::handled::{Handled, Parts};
use crate::transport::{Caller, PerConnection};

/// The command key the rules are asked for a `revert` (the wrapper does not know the command of the change; card).
pub const REVERT_COMMAND: &str = "change.revert";
/// The command key the rules are asked before a record is read (`page`: per record, a refused record is struck out; `blob`: refused with 403).
/// A rule that does not know it must allow it; a fail-closed rule that lists commands needs the line `form.read` (Stufe 4 read right).
pub const READ_COMMAND: &str = "form.read";
/// The command key the rules are asked before a change is delivered to a `watch` subscriber (per change, per record).
pub const WATCH_COMMAND: &str = "change.watch";

/// The clock of the wrapper: the "now" of `Ask.at` at a living call.
pub(crate) type Clock = Rc<dyn Fn() -> Utc>;

fn system_clock() -> Utc {
    Utc::from_millis(chrono::Utc::now().timestamp_millis())
}

/// Pattern: Template Method as a wrapper + Factory per connection - serves `FormSource` for a module `M` (the level is the module's;
/// of level 3 the wrapper itself knows the `where` of `page`, see [`Filterable`]).
///
/// No module can declare filters for a `where` (level 3) yet; the switch is private to this crate. From outside this does
/// not compile:
/// ```compile_fail
/// fn open<M: fs_interfaces::module::ModuleCore>(g: fs_rpc::Guarded<M>) -> fs_rpc::Guarded<M> {
///     g.filterable(Default::default())
/// }
/// ```
pub struct Guarded<M: ModuleCore> {
    core: Rc<M>,
    ports: Rc<Ports>,
    hub: Rc<WatchHub>,
    clock: Clock,
    filters: Rc<Filterable>,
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
        Self::with_clock(core, ports, Rc::new(system_clock))
    }

    /// Like [`new`](Self::new) with an own clock for `Ask.at` (tests; never a value from a caller).
    ///
    /// # Panics
    /// As [`new`](Self::new): outside a `LocalSet`, if the module's `feed` calls `spawn_local`.
    #[must_use]
    pub fn with_clock(core: M, ports: Ports, clock: Clock) -> Self {
        let core = Rc::new(core);
        let hub = Rc::new(WatchHub::new());
        let (weak, sink_hub, sink_clock) = (Rc::downgrade(&core), hub.clone(), clock.clone());
        // The break sink first: a loss between the two registrations would be missed. It holds the hub only (no cycle with the module).
        let break_hub = hub.clone();
        core.on_feed_break(Box::new(move |loss| break_hub.end_all(loss)));
        // A weak reference: the module holds the sink, the sink must not hold the module (no cycle).
        core.feed(Box::new(move |change: &ChangeRef| {
            if let Some(core) = weak.upgrade() {
                sink_hub.publish(core.rules(), sink_clock(), change);
            }
        }));
        Self {
            core,
            ports: Rc::new(ports),
            hub,
            clock,
            filters: Rc::new(Filterable::none()),
        }
    }

    /// Declares which forms take a `where`. NOT public and called only by the tests of this crate: no module can declare
    /// filters until the filter is applied in the door itself (package OM-4e) - the door strikes records and hidden fields
    /// AFTER the module answered, so a module that filters would filter on what the asker is not given. With OM-4e this
    /// switch is deleted, not opened.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn filterable(mut self, filters: Filterable) -> Self {
        self.filters = Rc::new(filters);
        self
    }

    /// The wrapped module (for a test or a program that needs its own counters; never a way around the rules).
    #[must_use]
    pub fn core(&self) -> &Rc<M> {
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

    /// The door of ONE run: serve it on a listener only that run can reach.
    #[must_use]
    pub fn door(&self, run: Rc<Run>) -> RunDoor<M> {
        RunDoor {
            of: Guarded {
                core: self.core.clone(),
                ports: self.ports.clone(),
                hub: self.hub.clone(),
                clock: self.clock.clone(),
                filters: self.filters.clone(),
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
        new_client(Conn {
            core: self.core.clone(),
            hub: self.hub.clone(),
            clock: self.clock.clone(),
            seat,
            ports: self.ports.clone(),
            filters: self.filters.clone(),
        })
    }

    fn open(&self, caller: &Caller, run: Option<Rc<Run>>) -> form_source::Client {
        self.connect_seat(self.ports.seat(caller, run).map(Rc::new))
    }
}

impl<P: Parts> Guarded<Handled<P>> {
    /// Pattern: Factory Method - the ONE way to a generic core ([`Handled`]): it exists only wrapped, and it shares the seat
    /// ledger of `ports`, so it stamps a command only for a context that a seat of THESE ports made and that still lives.
    ///
    /// # Panics
    /// As [`new`](Self::new): outside a `LocalSet`, if the module's `feed` calls `spawn_local`.
    #[must_use]
    pub fn handled(module: P, ports: Ports) -> Self {
        Self::handled_with_clock(module, ports, Rc::new(system_clock))
    }

    /// Like [`handled`](Self::handled) with an own clock (tests; never a value from a caller). It is the ONE clock of both:
    /// the rules are asked and the command is stamped from the same source.
    ///
    /// # Panics
    /// As [`new`](Self::new).
    #[must_use]
    pub fn handled_with_clock(module: P, ports: Ports, clock: Clock) -> Self {
        let core = Handled::seated(module, ports.seats.clone(), clock.clone());
        Self::with_clock(core, ports, clock)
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
