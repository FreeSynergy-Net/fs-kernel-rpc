//! What a module reads at one other module: its own declaration, as data.
//!
//! Pattern: Value Object - a module name and the kinds read there.

use fs_kernel_rights::KindSet;
use fs_kernel_types::ProviderName;

/// Pattern: Value Object - "I read these kinds at that module". A declaration grants nothing: the pair must also be listed
/// (`data/socket_links.toml`), and only the kinds listed there are read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadsAt {
    module: ProviderName,
    kinds: KindSet,
}

impl ReadsAt {
    /// The `kinds` read at `module`.
    #[must_use]
    pub fn new(module: ProviderName, kinds: KindSet) -> Self {
        Self { module, kinds }
    }

    /// The module read from.
    #[must_use]
    pub fn module(&self) -> &ProviderName {
        &self.module
    }

    /// The kinds read there.
    #[must_use]
    pub fn kinds(&self) -> &KindSet {
        &self.kinds
    }
}
