//! The hub capability `SettingsHub`, one per connection with its seat.
//!
//! Pattern: Facade (see the module above).

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use fs_kernel_interfaces::module::Actor as Connected;
use fs_kernel_way::{Caller, CallerError};
use fs_rpc::{PerConnection, Ports, READ_COMMAND, Run, Seat};
use fs_settings::{Actor, InstanceStore, ProgramName, SettingsStore};

use super::SettingsService;
use super::door::Door;
use super::guard::Guard;
use super::listeners::Listeners;
use super::{admin, store};
use crate::problem::to_problem;
use crate::settings_capnp::settings_hub;
use crate::wire::{write_lock, write_snapshot};

/// What every capability of one service shares.
pub(crate) struct Shared<S: ?Sized, I: ?Sized> {
    pub(crate) svc: SettingsService<S, I>,
    pub(crate) guard: Arc<Guard>,
    pub(crate) listeners: Listeners,
    /// The ports of the seat ([`Ports::seat`]), made of `actors` and `persons`.
    ports: Ports,
    next: Cell<u64>,
}

impl<S, I> SettingsService<S, I>
where
    S: SettingsStore + ?Sized + 'static,
    I: InstanceStore + ?Sized + 'static,
{
    /// What to hand to `fs_rpc::serve_callers` / `run_until_signal_callers`: a `SettingsHub` for EACH connection, built with the caller the
    /// system named. No capability that carries a caller is kept in state the connections share (fs-rpc H2).
    #[must_use]
    pub fn callers(self) -> SettingsCallers<S, I> {
        self.callers_with(|ports| ports)
    }

    /// [`Self::callers`] for a host that starts runs: `wire` says where the permits of their profiles are read
    /// ([`Ports::with_permits`]) and how their conditions are asked ([`Ports::with_conditions`]). Without it a run reads nothing.
    #[must_use]
    pub fn callers_with(self, wire: impl FnOnce(Ports) -> Ports) -> SettingsCallers<S, I> {
        let (actors, persons) = (self.actors.clone(), self.persons.clone());
        let ports = Ports::new(
            move |c: &Caller| match actors.actor(c) {
                Actor::Person => Connected::Person,
                _ => Connected::Bot,
            },
            move |c: &Caller| persons(c),
        );
        SettingsCallers {
            shared: Rc::new(Shared {
                guard: Arc::new(Guard::new(self.catalog.clone())),
                svc: self,
                listeners: Listeners::default(),
                ports: wire(ports),
                next: Cell::new(1),
            }),
        }
    }
}

/// The program's side for fs-rpc: one hub capability per connection ([`PerConnection`]).
pub struct SettingsCallers<S: ?Sized, I: ?Sized> {
    shared: Rc<Shared<S, I>>,
}

impl<S, I> PerConnection for SettingsCallers<S, I>
where
    S: SettingsStore + ?Sized + 'static,
    I: InstanceStore + ?Sized + 'static,
{
    fn bootstrap(&mut self, caller: &Caller) -> capnp::capability::Client {
        self.open(caller, None)
    }

    fn refused(&mut self, why: &CallerError) {
        if let Some(note) = &self.shared.svc.refused_note {
            note(why.code());
        }
    }
}

impl<S, I> SettingsCallers<S, I>
where
    S: SettingsStore + ?Sized + 'static,
    I: InstanceStore + ?Sized + 'static,
{
    /// The hub of a connection that belongs to `run`, made by whoever makes the connection (never from a call):
    /// it reads only what its permit lists, filtered like a bot, and writes nothing.
    #[must_use]
    pub fn connect_run(&mut self, caller: &Caller, run: &Rc<Run>) -> capnp::capability::Client {
        self.open(caller, Some(run.clone()))
    }

    /// The ports of this service's seats (to start a run).
    #[must_use]
    pub fn ports(&self) -> &Ports {
        &self.shared.ports
    }

    /// The hub for a seat that exists already: a service that serves another door on the SAME connection makes the seat
    /// once ([`Ports::seat`]) and gives it to both, so the connection is one. `None`: refused everything.
    #[must_use]
    pub fn connect_seat(
        &mut self,
        caller: &Caller,
        seat: Option<Rc<Seat>>,
    ) -> capnp::capability::Client {
        self.hub(caller, seat)
    }

    fn open(&self, caller: &Caller, run: Option<Rc<Run>>) -> capnp::capability::Client {
        let seat = self.shared.ports.seat(caller, run).map(Rc::new);
        self.hub(caller, seat)
    }

    fn hub(&self, caller: &Caller, seat: Option<Rc<Seat>>) -> capnp::capability::Client {
        // A caller whose id cannot make an actor is REFUSED, with the code `caller-unknown` on every call and a line in the log (never served
        // under `unknown`, never under the name).
        let Some(seat) = seat.filter(|_| crate::identity::id_usable(caller.id())) else {
            if let Some(note) = &self.shared.svc.refused_note {
                note(crate::problem::CALLER_UNKNOWN);
            }
            return capnp_rpc::new_client::<settings_hub::Client, _>(super::refused::Refused)
                .client;
        };
        capnp_rpc::new_client::<settings_hub::Client, _>(Hub {
            door: Rc::new(Door {
                cx: seat.context(),
                owner: self.shared.svc.owner.clone(),
                seat,
            }),
            shared: self.shared.clone(),
            caller: caller.clone(),
        })
        .client
    }
}

struct Hub<S: ?Sized, I: ?Sized> {
    shared: Rc<Shared<S, I>>,
    /// The caller of THIS connection (the hub was built for it).
    caller: Caller,
    /// The seat of THIS connection, fixed when the hub was built.
    door: Rc<Door>,
}

/// A `Coded` as the RPC error a client reads back.
pub(crate) fn err(c: &crate::Coded<fs_settings::SettingCode>) -> capnp::Error {
    to_problem(c).into_error()
}

/// Runs a sync port call on the blocking pool.
pub(crate) async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, capnp::Error> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| fs_rpc::failed(format!("port call: {e}")))
}

#[allow(clippy::unused_async_trait_impl)] // the generated server trait is async
impl<S, I> settings_hub::Server for Hub<S, I>
where
    S: SettingsStore + ?Sized + 'static,
    I: InstanceStore + ?Sized + 'static,
{
    async fn open(
        self: Rc<Self>,
        params: settings_hub::OpenParams,
        mut results: settings_hub::OpenResults,
    ) -> Result<(), capnp::Error> {
        let name = ProgramName::new(params.get()?.get_program()?.to_str()?).map_err(|c| err(&c))?;
        let access = store::Access::Own(name);
        let store = store::StoreImpl::new(self.shared.clone(), access, self.door.clone());
        results.get().set_store(capnp_rpc::new_client(store));
        Ok(())
    }

    async fn manage(
        self: Rc<Self>,
        _: settings_hub::ManageParams,
        mut results: settings_hub::ManageResults,
    ) -> Result<(), capnp::Error> {
        let store =
            store::StoreImpl::new(self.shared.clone(), store::Access::All, self.door.clone());
        results.get().set_store(capnp_rpc::new_client(store));
        Ok(())
    }

    async fn admin(
        self: Rc<Self>,
        params: settings_hub::AdminParams,
        mut results: settings_hub::AdminResults,
    ) -> Result<(), capnp::Error> {
        // `by` is what the client CLAIMS: it goes to the host's record of claims and is ignored otherwise.
        let claimed = params.get()?.get_by()?.to_str()?.to_owned();
        if let Some(note) = &self.shared.svc.claimed_by {
            note(&claimed);
        }
        let Some(instance) = self.shared.svc.instance.clone() else {
            return Err(fs_rpc::unsupported(&fs_kernel_interfaces::Unsupported::new(
                "settings.admin",
                "this is the person's service; the administrator's commands go to the instance service",
            )));
        };
        let actor = (self.shared.svc.actor_of)(&self.caller);
        let os_user = (self.shared.svc.os_user)(&self.caller);
        results
            .get()
            .set_admin(capnp_rpc::new_client(admin::AdminImpl::new(
                self.shared.clone(),
                instance,
                (actor, os_user),
                self.door.clone(),
            )));
        Ok(())
    }

    async fn instance(
        self: Rc<Self>,
        _: settings_hub::InstanceParams,
        mut results: settings_hub::InstanceResults,
    ) -> Result<(), capnp::Error> {
        self.shared.clears(&self.door, READ_COMMAND).await?;
        let Some(instance) = self.shared.svc.instance.clone() else {
            // The person's service in v1: the instance layer is empty (c0 decision 5).
            results.get().init_values();
            results.get().init_locks(0);
            return Ok(());
        };
        let held = blocking(move || instance.instance()).await?;
        let held = self.shared.guard.instance(self.door.view(), held);
        let mut out = results.get();
        write_snapshot(out.reborrow().init_values(), &held.values);
        let mut locks = out.init_locks(u32::try_from(held.locks.len()).unwrap_or(0));
        for (i, (key, lock)) in (0..).zip(&held.locks) {
            let mut e = locks.reborrow().get(i);
            e.set_key(key.as_str());
            if let Some(v) = held.values.values.get(key) {
                crate::wire::write_raw(e.reborrow().init_value(), v);
            }
            write_lock(e.init_lock(), lock);
        }
        Ok(())
    }
}

impl<S: ?Sized, I: ?Sized> Shared<S, I> {
    /// Step (2b) on `door`'s seat, before a port is read or a watch is taken.
    pub(crate) async fn clears(&self, door: &Door, command: &str) -> Result<(), capnp::Error> {
        door.clears(&self.ports, command, (self.svc.now)())
            .await
            .map_err(|c| err(&c))
    }

    pub(crate) fn next_id(&self) -> u64 {
        let id = self.next.get();
        self.next.set(id + 1);
        id
    }
}
