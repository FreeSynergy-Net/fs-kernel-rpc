//! The router of the socket links a module declared.
//!
//! Pattern: Factory Method - the socket twin of the linked root's `neighbours_of`: one read link per declared and listed pair.

use crate::way::Reach;
use std::io;
use std::rc::Rc;

use fs_kernel_interfaces::object::{Keyed as _, Router};
use fs_kernel_types::{CheckedName as _, ProviderName};

use super::link::SocketLink;
use super::pairs::Pairs;
use super::reads_at::ReadsAt;

fn refused(why: String) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, why)
}

/// The read links of the module `reader`, which runs as its own process, for what it `reads`; `place` says where a
/// module listens (a service passes the default place of the module on its way, [`Reach::default_of`](crate::Reach::default_of)). Nothing is dialled and no neighbour is
/// started here: a link dials at its first ask. `report` gets one line per link, at its first dial. Call it, and ask the
/// links, inside a `LocalSet`.
///
/// Each link offers `page` and `tree` of the declared AND listed kinds; every other call is refused as by a
/// [`Reader`](crate::Reader). SECURITY: until step 2 the link reads on the PERSON's seat.
///
/// # Errors
/// `PermissionDenied`: a declared pair is not listed (or names the reader itself). `InvalidInput`: two links claim one
/// kind. `InvalidData`: the shipped list does not read.
pub fn socket_neighbours(
    reader: &ProviderName,
    reads: &[ReadsAt],
    place: impl Fn(&ProviderName) -> Option<Reach>,
    report: impl Fn(&str) + 'static,
) -> io::Result<Router> {
    links(
        &Pairs::shipped()?,
        reader,
        reads,
        &place,
        &(Rc::new(report) as Rc<dyn Fn(&str)>),
    )
}

/// [`socket_neighbours`] with the list of the caller (the tests of the rows bring their own pairs).
pub(super) fn links(
    pairs: &Pairs,
    reader: &ProviderName,
    reads: &[ReadsAt],
    place: &dyn Fn(&ProviderName) -> Option<Reach>,
    report: &Rc<dyn Fn(&str)>,
) -> io::Result<Router> {
    let mut router = Router::new();
    for read in reads {
        let neighbour = read.module();
        let listed = pairs.kinds(reader, neighbour).ok_or_else(|| {
            refused(format!(
                "a socket read link {} -> {} is not on the list",
                reader.as_str(),
                neighbour.as_str()
            ))
        })?;
        let kinds = listed.meet(read.kinds());
        if kinds.is_empty() {
            continue;
        }
        let link = SocketLink::new(
            reader,
            neighbour,
            kinds,
            place(neighbour),
            pairs.answer(),
            report.clone(),
        );
        router.add(Box::new(link)).map_err(|no| {
            let why = format!(
                "the neighbours of {}: {} {}",
                reader.as_str(),
                no.kind().key(),
                no.detail()
            );
            io::Error::new(io::ErrorKind::InvalidInput, why)
        })?;
    }
    Ok(router)
}
