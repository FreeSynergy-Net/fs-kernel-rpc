//! The interface and the values of the provider table. Pattern: Value (an immutable table and the reasons of what is not in it).

use std::collections::BTreeMap;
use std::fmt;

use fs_kernel_trusted_path::FileRefusal;

/// Pattern: Repository – read only: which installed module provides a kind.
pub trait Providers {
    /// The module folder name that provides `kind`; `None` = refused.
    fn provider(&self, kind: &str) -> Option<String>;
}

/// Why a module folder gives no kind.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Why {
    /// The folder name is not a plain name (`[a-z0-9_-]+`).
    BadName,
    /// Its `types.bin` does not pass the checked read.
    File(FileRefusal),
    /// Its `types.bin` is not a valid type catalog (what the reader said).
    Damaged(String),
}

impl fmt::Display for Why {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadName => f.write_str("bad-name"),
            Self::File(why) => why.fmt(f),
            Self::Damaged(reason) => write!(f, "damaged: {reason}"),
        }
    }
}

/// Something that is not in the table, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refused {
    /// The system folder of the modules cannot be listed (whole or in part).
    Listing,
    /// One module folder.
    Folder {
        /// The folder name.
        module: String,
        /// The reason.
        why: Why,
    },
    /// A kind that more than one folder names: it has no provider.
    Kind {
        /// The kind.
        kind: String,
        /// The folders that name it, in name order.
        modules: Vec<String>,
    },
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Listing => f.write_str("the modules folder cannot be listed"),
            // `{:?}`: a folder name or a kind never writes a line of its own into the log
            Self::Folder { module, why } => {
                write!(f, "module {module:?} gives no kind ({why})")
            }
            Self::Kind { kind, modules } => {
                write!(f, "kind {kind:?} has no provider: named by {modules:?}")
            }
        }
    }
}

/// One reading of the module folders: kind to module folder name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProviderTable {
    kinds: BTreeMap<String, String>,
    refused: Vec<Refused>,
}

impl ProviderTable {
    /// The table of what the folders claim (`kind` to the folders that name it): a kind with two claims has no provider.
    pub(crate) fn from_claims(
        claims: BTreeMap<String, Vec<String>>,
        mut refused: Vec<Refused>,
    ) -> Self {
        let mut kinds = BTreeMap::new();
        for (kind, mut modules) in claims {
            match (modules.pop(), modules.is_empty()) {
                (Some(module), true) => {
                    kinds.insert(kind, module);
                }
                (last, _) => {
                    modules.extend(last);
                    refused.push(Refused::Kind { kind, modules });
                }
            }
        }
        Self { kinds, refused }
    }

    /// The module folder name that provides `kind`.
    #[must_use]
    pub fn get(&self, kind: &str) -> Option<&str> {
        self.kinds.get(kind).map(String::as_str)
    }

    /// Every `(kind, module)` in kind order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.kinds.iter().map(|(k, m)| (k.as_str(), m.as_str()))
    }

    /// What is not in the table, with the reason.
    #[must_use]
    pub fn refused(&self) -> &[Refused] {
        &self.refused
    }
}
