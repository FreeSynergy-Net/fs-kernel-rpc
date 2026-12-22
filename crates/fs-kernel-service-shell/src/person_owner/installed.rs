//! The owner source of an installed program: the person "me" of the module `person`.
//!
//! Pattern: Factory Method - builds the `LocalOwner` of a shipped service: the [`PersonServiceOwner`] of the usual place; where the
//! program cannot tell that place, a Null Object that fails closed says so (`Unreachable`).

use std::path::Path;

use fs_kernel_interfaces::owner::{LocalOwner, OwnerProblem};
use fs_kernel_types::PersonRef;

use super::PersonServiceOwner;
use crate::edge::edge_way;

/// The source [`installation_source`] builds: the module person, or the answer that its place is unknown.
pub struct InstalledOwner(Box<dyn LocalOwner>);

impl LocalOwner for InstalledOwner {
    fn owner(&self) -> Result<PersonRef, OwnerProblem> {
        self.0.owner()
    }
}

/// The source to hand to `serve_late`: the service of the module person on its usual socket, started if none runs (never found on
/// `PATH`), with no window and no waiting (the kit asks on its own thread, at its own pace, and keeps asking to see a drift).
#[must_use]
pub fn installation_source(running: &Path) -> InstalledOwner {
    InstalledOwner(match PersonServiceOwner::standard(edge_way(), running) {
        Some(owner) => Box::new(owner),
        None => Box::new(NoPlace),
    })
}

/// The program knows neither its own place nor a place for the socket: the module person cannot be asked.
struct NoPlace;

impl LocalOwner for NoPlace {
    fn owner(&self) -> Result<PersonRef, OwnerProblem> {
        Err(OwnerProblem::Unreachable {
            reason: "the place of the module person is unknown (no absolute path of this program, or no place for the socket)".into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A relative path of the program gives no place to look for the service: it is told, never guessed.
    #[test]
    fn a_program_without_an_absolute_path_cannot_ask_the_module_person() {
        let got = installation_source(Path::new("some-service")).owner();
        let Err(OwnerProblem::Unreachable { reason }) = got else {
            panic!("{got:?}");
        };
        assert!(reason.contains("module person"), "{reason}");
    }
}
