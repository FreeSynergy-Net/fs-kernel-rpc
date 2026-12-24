//! The module that defines `me`: a SEALED closed set of one.
//!
//! Pattern: Sealed value (a closed set of exactly one; no constructor outside this file, so no other module can be named as the
//! definer) + Specification (where its program file may come from: the system folder only, checked as a system place).
//!
//! `me` (the owner of this device) is a fact of the module `person`; every other module asks person for it. The program of that
//! module is therefore never a bundled one and never one the caller names: it is the file of the SYSTEM folder of the modules that a
//! verified install filled (root-owned, not writable by others, no link on the way). The host program refuses `--module person`
//! (it serves sheets, and `me` is not a sheet), and the starter starts person through its own program by [`DefinerOfMe::service`].
//! A closed set stays Rust code: what is a definer of `me` is a security fact, not data a sheet or a package can add to.

use std::path::PathBuf;

use crate::layout::system_modules_dir;
use crate::module::{ModulePlaces, ModuleRefusal};
use crate::places::SystemPlaces;

/// The one module that defines `me`. Only [`DEFINER_OF_ME`] is a value of this type; the field is private, so no other crate (and no
/// other file of this one) can make a second:
///
/// ```compile_fail
/// let other = fs_kernel_trusted_path::DefinerOfMe { _sealed: () };
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DefinerOfMe {
    _sealed: (),
}

/// The module that defines `me`: `person`.
pub const DEFINER_OF_ME: DefinerOfMe = DefinerOfMe { _sealed: () };

/// The folder name of the module that defines `me`.
const NAME: &str = "person";

impl DefinerOfMe {
    /// The module name (`person`).
    #[must_use]
    pub const fn name(&self) -> &'static str {
        NAME
    }

    /// Is `module` the one that defines `me`? The host program asks this to refuse `--module person`.
    #[must_use]
    pub fn is(&self, module: &str) -> bool {
        module == NAME
    }

    /// The program file of the definer, in the SYSTEM folder of the modules only (never a bundled folder), checked as a system place.
    ///
    /// # Errors
    /// The first border that is hit, see [`ModuleRefusal`]; `no-service` where the system has no folder of modules or no person.
    pub fn service(&self) -> Result<PathBuf, ModuleRefusal> {
        ModulePlaces::new(None, system_modules_dir(), SystemPlaces::standard()).service(NAME)
    }

    /// [`Self::service`] with another system folder and check. Only behind the feature `test-support`, which no program switches on
    /// (a normal build has no such function: a caller must never choose where the definer's program comes from). The bundled place
    /// is never asked, whatever the caller passes.
    ///
    /// # Errors
    /// See [`Self::service`].
    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub fn service_in(
        &self,
        system: Option<PathBuf>,
        trust: SystemPlaces,
    ) -> Result<PathBuf, ModuleRefusal> {
        ModulePlaces::new(None, system, trust).service(NAME)
    }
}
