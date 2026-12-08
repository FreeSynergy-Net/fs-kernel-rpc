//! The doors of a service: what answers on its connections.
//!
//! Pattern: Factory Method ([`DoorStart::doors`]) + Adapter (every [`ServiceStart`] is a [`DoorStart`] with the one door of
//! its owner). Extends: [`ModuleService`].

use std::io;

use fs_rpc::handled::Handled;
use fs_rpc::{OwnerService, PerConnection, Start};
use fs_types::PersonRef;

use crate::{ModuleService, ServiceStart};

/// Pattern: Factory Method - the service builds what answers on a connection, for example two doors on ONE seat
/// (`Ports::seat`, `connect_seat`, `fs_rpc::with_form_source`). Make ONE `Ports` from `start` (`Start::ports_with`) and
/// take every seat from it.
///
/// The `start` is made by the shell and is the same value a linked program hands to a `fs_rpc::Maker`, so one `build`
/// serves both: the checked data folder, the actor [`fs_rpc::OsUserIsPerson`], the stop and the work under way of this
/// serving, and the owner. The service chooses none of them.
#[allow(async_fn_in_trait)]
pub trait DoorStart: ModuleService {
    /// What answers on a connection.
    type Doors: PerConnection + 'static;

    /// The doors over a fixed sample. The default: there is none.
    ///
    /// # Errors
    /// There is no sample, or it cannot be built.
    fn sample_doors(&self) -> io::Result<Self::Doors> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "this service has no sample",
        ))
    }

    /// The real doors.
    ///
    /// # Errors
    /// The store cannot be opened.
    async fn doors(&self, start: &Start) -> io::Result<Self::Doors>;
}

impl<S: ServiceStart> DoorStart for S {
    type Doors = OwnerService<Handled<S::Parts>>;

    fn sample_doors(&self) -> io::Result<Self::Doors> {
        let (parts, me) = self.sample()?;
        owner_door(self, parts, me)
    }

    async fn doors(&self, start: &Start) -> io::Result<Self::Doors> {
        let me = start.owner().cloned().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "a module of parts needs its owner")
        })?;
        let data = crate::DataDir::prepare(start.data())?;
        let parts = self.open(&data, &me).await?;
        owner_door(self, parts, me)
    }
}

fn owner_door<S: ServiceStart>(
    start: &S,
    parts: S::Parts,
    me: PersonRef,
) -> io::Result<OwnerService<Handled<S::Parts>>> {
    let program = start.identity().program;
    let core = Handled::new(parts).map_err(|refused| io::Error::other(refused.detail))?;
    Ok(OwnerService::new(core, me).reporting(move |why| {
        eprintln!("{program}: connection dropped, the system did not say who it is: {why}");
    }))
}
