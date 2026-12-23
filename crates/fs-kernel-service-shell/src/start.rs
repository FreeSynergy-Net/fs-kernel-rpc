//! What a module states about its start.
//!
//! Pattern: Template Method (the hooks of [`serve`](crate::serve)).

use std::io;
use std::path::PathBuf;

use fs_kernel_types::PersonRef;
use fs_kernel_types::ProviderName;
use fs_kernel_types::contract_name::CheckedName;
use fs_rpc::ServerIdentity;
use fs_rpc::handled::Parts;

use crate::ModuleName;
use fs_kernel_trusted_path::PrivateDataDir;

/// Pattern: Value Object - what the service serves, for `--help`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct About(pub &'static str);

/// Pattern: Template Method hooks - what every module service says about itself.
pub trait ModuleService {
    /// The module's name: socket and data folder follow from it.
    fn module(&self) -> ModuleName;

    /// The program and its version, for `Control.version` and the lines on stderr.
    fn identity(&self) -> ServerIdentity;

    /// A line for `--help` about what is served.
    fn about(&self) -> About {
        About::default()
    }

    /// The data folder when no `--data` names one: `modules/<name>`. `None`: there is none here, so `--data` is needed.
    fn default_data(&self) -> Option<PathBuf> {
        crate::options::default_data_dir(&self.module().data())
    }

    /// Who provides, as the empty door says it in `hello` before the module exists (`serve_late`). The default is the module's
    /// name; a name that is not a provider name (it starts with a digit) gets `module-` in front, so the answer is always one. The fallback cannot panic: `ModuleName` allows 1 to 40 bytes of `a-z`, `0-9`, `-`, and `module-` plus those is a letter first and at most 47 bytes, inside the provider rules (letter first, at most 128 bytes, `a-z0-9-_.`).
    fn provider(&self) -> ProviderName {
        let name = self.module().as_str();
        ProviderName::parse(name)
            .or_else(|_| ProviderName::parse(&format!("module-{name}")))
            .expect("a module name (at most 40 bytes of a-z, 0-9, hyphens) is a provider name with `module-` in front")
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
    async fn open(&self, data: &PrivateDataDir, me: &PersonRef) -> io::Result<Self::Parts>;
}
