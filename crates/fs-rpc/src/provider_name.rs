//! The name of a module as a provider.
//!
//! Pattern: Value Object - checked once, then read as written. It lives here until the contract has it
//! (fs-kernel-interfaces 0.7.0, CUT-module-kit KC-2); then this is a re-export.

use fs_types::{CheckedName, TypeProblem};

/// The longest provider name, in bytes.
const PROVIDER_NAME_MAX: usize = 128;

/// Pattern: Value Object - the provider key of a module (`net.example.catalog`): 1 to 128 bytes of ASCII letters,
/// digits, `-`, `_`, `.`, the first a letter. Case counts.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProviderName(String);

impl CheckedName for ProviderName {
    fn parse(text: &str) -> Result<Self, TypeProblem> {
        let Some(first) = text.bytes().next() else {
            return Err(TypeProblem::Empty);
        };
        if text.len() > PROVIDER_NAME_MAX {
            return Err(TypeProblem::TooLong);
        }
        let inside = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.');
        if !first.is_ascii_alphabetic() || !text.bytes().all(inside) {
            return Err(TypeProblem::Character);
        }
        Ok(Self(text.to_owned()))
    }

    fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ProviderName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
