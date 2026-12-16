//! The doors of a service: what answers on its connections.
//!
//! Pattern: Factory Method ([`DoorStart::doors`]) + Adapter (every [`ServiceStart`] is a [`DoorStart`] with the one door of
//! its owner). Extends: [`ModuleService`].

use std::io;

use fs_rpc::handled::Handled;
use fs_rpc::{OwnerService, PerConnection, ReadsAt, Start};
use fs_types::PersonRef;

use crate::{DeclarationFile, ModuleService, ServiceStart};

/// Pattern: Factory Method - the service builds what answers on a connection, for example two doors on ONE seat
/// (`Ports::seat`, `connect_seat`, `fs_rpc::with_form_source`). Make ONE `Ports` from `start` (`Start::ports_with`) and
/// take every seat from it.
///
/// The `start` is made by the shell and is the same value a linked program hands to a `fs_rpc::Maker`, so one `build`
/// serves both: the checked data folder, the actor [`fs_rpc::OsUserIsPerson`], the stop and the work under way of this
/// serving, and the owner. The service chooses none of them.
///
/// WITHOUT AN OWNER: the shell does not ask for doors at all, unless the [declaration](Self::declaration) says
/// `"owner": "optional"`. Then `start.owner()` is `None`, `Start::ports` fails, and the service MUST refuse, until it is
/// started again with an owner: every change (each command, revert, lock, administration), the form source and every door
/// that acts for the owner; nobody is owner or administrator, and a run gets nothing. All it may serve is reading, for
/// the connections the door already admits (the service's own OS user). The shell cannot see into a service's own
/// contract: the service holds these rows with tests of its own. A [`ServiceStart`] never starts without an owner.
#[allow(async_fn_in_trait)]
pub trait DoorStart: ModuleService {
    /// What answers on a connection.
    type Doors: PerConnection + 'static;

    /// The declaration of the module, where it says whether it starts without an owner. The default says nothing: the
    /// owner is required.
    fn declaration(&self) -> DeclarationFile {
        DeclarationFile::default()
    }

    /// What the module reads at modules that run as their own processes: the shell then puts a read link of each into
    /// the start value (`Start::neighbours`), dialled at the first ask. The default: nothing, and nothing is dialled.
    /// State it from the SAME constant as `fs_rpc::Maker::reads`. A pair that is not listed in `fs-rpc` stops the start.
    fn reads_at(&self) -> Vec<ReadsAt> {
        Vec::new()
    }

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
    let core =
        Handled::new(parts).map_err(|refused| io::Error::other(refused.detail().to_owned()))?;
    Ok(OwnerService::new(core, me).reporting(move |why| {
        eprintln!("{program}: connection dropped, the system did not say who it is: {why}");
    }))
}
