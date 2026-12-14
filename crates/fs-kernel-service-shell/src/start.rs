//! What a module states about its start.
//!
//! Pattern: Template Method (the hooks of [`serve`](crate::serve)).

use std::io;
use std::path::PathBuf;

use fs_rpc::ServerIdentity;
use fs_rpc::handled::Parts;
use fs_types::contract_name::CheckedName;
use fs_types::{PersonRef, ProviderName};

use crate::{DataDir, ModuleName};

/// Pattern: Value Object - what the service serves, for `--help`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct About(pub &'static str);

/// Pattern: Template Method hooks - what every module service says about itself.
pub trait ModuleService {
    /// The module's name: socket and data folder follow from it.
    fn module(&self) -> ModuleName;

    /// The program and its version, for `Control.version` and the lines on stderr.
    fn identity(&self) -> ServerIdentity;

    /// Who provides, as the empty door of [`serve_late`](crate::serve_late) says it in `hello` before the module exists. The
    /// default is the module's name.
    ///
    /// # Panics
    /// The module's name is not a provider name (a provider starts with a letter; a module name may start with a digit): a module
    /// with such a name states this hook itself. `every_module_name_of_letters_is_a_provider_name` holds the rest.
    fn provider(&self) -> ProviderName {
        ProviderName::parse(self.module().as_str())
            .expect("a module name that starts with a letter is a provider name")
    }

    /// A line for `--help` about what is served.
    fn about(&self) -> About {
        About::default()
    }

    /// The data folder when no `--data` names one: `modules/<name>`. `None`: there is none here, so `--data` is needed.
    fn default_data(&self) -> Option<PathBuf> {
        fs_rpc::default_data_dir(&self.module().data())
    }
}

/// Pattern: Template Method hooks - a module of [`Parts`]: the shell puts it behind the one door of its owner
/// (`fs_rpc::OwnerService`). It never starts without an owner. A service with doors of its own states
/// [`DoorStart`](crate::DoorStart) instead.
#[allow(async_fn_in_trait)]
pub trait ServiceStart: ModuleService {
    /// The parts of the module.
    type Parts: Parts + 'static;

    /// The fixed sample and the sample person its rules know. No folder, no store, nothing of the real person.
    ///
    /// # Errors
    /// The sample cannot be built.
    fn sample(&self) -> io::Result<(Self::Parts, PersonRef)>;

    /// The real parts over the store in `data`, for the owner `me`.
    ///
    /// # Errors
    /// The store cannot be opened.
    async fn open(&self, data: &DataDir, me: &PersonRef) -> io::Result<Self::Parts>;
}
