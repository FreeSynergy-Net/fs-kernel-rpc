//! The links a linked root hands a module to the modules it needs.
//!
//! Pattern: Factory Method per kind of link (redeem-only, read-only), both stamped with the holder's key; a module gets
//! only what it needs and declared.

use std::io;
use std::rc::Rc;

use fs_kernel_interfaces::object::{Keyed as _, Router};
use fs_kernel_rights::KindSet;
use fs_kernel_types::CheckedName;

use super::owner::Owner;
use super::{Living, Maker, Start};
use crate::ProviderName;
use crate::linked::composition::Composition;
use crate::{Stop, Underway};
use fs_kernel_interfaces::vault::NoVaultAccess;
use fs_kernel_way::Caller;

/// Where the door of the module `key` redeems: one redeem-only link per needed module, stamped with `key`.
///
/// # Errors
/// `InvalidInput`: two needed modules claim one kind (or one provider key): nobody is asked then, the start is refused.
pub(super) fn owners_of(
    key: &str,
    needs: &[&str],
    living: &[Living],
    caller: &Caller,
) -> io::Result<Router> {
    let mut owners = Router::new();
    for need in needs {
        let door = living
            .iter()
            .find(|l| l.key == *need)
            .and_then(|l| l.module.redeemable());
        if let Some(door) = door {
            let link = Box::new(door.redeemer_for(key, caller));
            owners.add(link).map_err(|no| {
                let why = format!("the owners of {key}: {} {}", no.kind().key(), no.detail());
                io::Error::new(io::ErrorKind::InvalidInput, why)
            })?;
        }
    }
    Ok(owners)
}

/// What the module `key` reads: one read link per needed module that lists `key` among its readers and publishes a kind of
/// `reads`, stamped with `key`.
///
/// # Errors
/// `InvalidInput`: `key` is no provider name, or two needed modules publish one kind: nobody is asked then, the start is
/// refused.
pub(super) fn neighbours_of(
    key: &str,
    needs: &[&str],
    reads: &KindSet,
    living: &[Living],
    caller: &Caller,
) -> io::Result<Router> {
    let mut neighbours = Router::new();
    if reads.is_empty() {
        return Ok(neighbours);
    }
    let holder = ProviderName::parse(key).map_err(|_| {
        let why = format!("{key} reads from neighbours but is no provider name");
        io::Error::new(io::ErrorKind::InvalidInput, why)
    })?;
    for need in needs {
        let module = living.iter().find(|l| l.key == *need).map(|l| &l.module);
        // The PUBLISHER names who reads: a holder it does not list gets no link at all, whatever it declared.
        let door = module
            .filter(|module| module.readers().allows(&holder))
            .and_then(|module| module.readable());
        let link = door.map(|door| door.reader_for(&holder, reads, caller));
        if let Some(link) = link.filter(|link| !link.is_empty()) {
            neighbours.add(Box::new(link)).map_err(|no| {
                let why = format!(
                    "the neighbours of {key}: {} {}",
                    no.kind().key(),
                    no.detail()
                );
                io::Error::new(io::ErrorKind::InvalidInput, why)
            })?;
        }
    }
    Ok(neighbours)
}

/// The start value of the module `key` that IS made: its checked data folder, the owner told, the links to the modules it needs
/// and the Null Object for the vault (no composition choice names a real door yet, V6). Called only after the owner state said
/// to make the module, so nothing is minted for one that is not made.
///
/// # Errors
/// The data folder is not private, or the links are refused (see [`owners_of`] and [`neighbours_of`]).
pub(super) fn start_for(
    composition: &Composition,
    maker: &dyn Maker,
    key: &str,
    owner: &Owner,
    living: &[Living],
    (stop, underway): (&Stop, &Underway),
) -> io::Result<Start> {
    let actor = composition.actor_of(key);
    let data = fs_kernel_trusted_path::PrivateDataDir::prepare(
        &(composition.places)(key),
        &crate::host_folder_check(),
    )?;
    let mut start = Start::new(data, move |c: &Caller| actor.actor(c))
        .with_ending(stop.clone(), underway.clone());
    if let Some(now) = composition.now.clone() {
        start = start.with_clock(now);
    }
    start = owner.handed_to(start);
    if let Some(me) = composition.own.clone() {
        start = start.with_self_caller(me);
    }
    let owners = owners_of(key, maker.needs(), living, &composition.caller())?;
    start = start.with_owners(owners);
    let caller = composition.caller();
    let neighbours = neighbours_of(key, maker.needs(), maker.reads(), living, &caller)?;
    start = start.with_neighbours(neighbours);
    Ok(start.with_vault_door(Rc::new(NoVaultAccess)))
}
