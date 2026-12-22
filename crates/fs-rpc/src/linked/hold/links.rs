//! The links a linked root hands a module to the modules it needs.
//!
//! Pattern: Factory Method per kind of link (redeem-only, read-only), both stamped with the holder's key; a module gets
//! only what it needs and declared.

use std::io;

use fs_kernel_interfaces::object::{Keyed as _, Router};
use fs_kernel_rights::KindSet;
use fs_kernel_types::CheckedName;

use super::Living;
use crate::ProviderName;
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
