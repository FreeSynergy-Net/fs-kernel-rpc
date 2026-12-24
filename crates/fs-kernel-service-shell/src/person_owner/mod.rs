//! The owner source of an installed program: the person "me" of the module `person`, asked from its service.
//!
//! Pattern: Factory Method (`installation_source` builds the `LocalOwner` of a shipped service) over a Proxy of the person service
//! (`PersonServiceOwner`) and a Specification of where its program file may come from (`service_program`). It sits in the shell, not
//! in the module person, so that the host of every module can ask for its owner without depending on the person module.

mod installed;
mod owner;
mod program;
mod read;

pub use installed::{InstalledOwner, installation_source};
pub use owner::PersonServiceOwner;
pub use program::service_program;

/// The program name of the module person (its socket, its folder in the modules directory).
pub(crate) const PROGRAM: &str = "person";
/// The form of the module person that shows "me" (one record: the person of the installation). Forms are asked by their VERSIONED
/// name (`<name>@<major>.<minor>.<patch>`, as the module declares it): the bare `me` is `form-source-unknown-form` (404) at person.
pub(crate) const FORM_ME: &str = "me@1.0.0";
