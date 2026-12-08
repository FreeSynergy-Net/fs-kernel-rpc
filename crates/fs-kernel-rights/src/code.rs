//! The code of a refusal.
//!
//! Pattern: Value Object - parsed once, then only handed on; it turns itself into the verdict of the contract.

use fs_interfaces::module::Verdict;

/// The longest code taken.
const MAX: usize = 64;

/// Pattern: Value Object - a refusal code: lower case ASCII words and digits joined by `-`, at most 64 bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RefusalCode(&'static str);

impl RefusalCode {
    /// The code written as `text`, or `None` if `text` is no code (a sentence, an empty word, a stray `-`).
    #[must_use]
    pub const fn parse(text: &'static str) -> Option<Self> {
        let bytes = text.as_bytes();
        if bytes.is_empty() || bytes.len() > MAX {
            return None;
        }
        let mut i = 0;
        // A `-` at the start counts as a second `-` in a row.
        let mut after_hyphen = true;
        while i < bytes.len() {
            match bytes[i] {
                b'a'..=b'z' | b'0'..=b'9' => after_hyphen = false,
                b'-' if !after_hyphen => after_hyphen = true,
                _ => return None,
            }
            i += 1;
        }
        if after_hyphen {
            return None;
        }
        Some(Self(text))
    }

    /// The text, for the wire and for words to a person.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.0
    }

    /// The refusal of the contract with this code.
    #[must_use]
    pub fn verdict(self) -> Verdict {
        Verdict::deny(self.0)
    }

    /// For the codes of this crate: a bad one does not compile.
    const fn fixed(text: &'static str) -> Self {
        match Self::parse(text) {
            Some(code) => code,
            None => panic!("no refusal code"),
        }
    }
}

/// The caller is not proven a person.
pub const NOT_A_PERSON: RefusalCode = RefusalCode::fixed("not-a-person");
/// There is no living connection behind the context.
pub const NO_CONNECTION: RefusalCode = RefusalCode::fixed("no-connection");
/// The context acts for another person than the owner of this installation.
pub const NOT_THE_OWNER: RefusalCode = RefusalCode::fixed("not-the-owner");
/// The command is not one of those that pass.
pub const READ_ONLY: RefusalCode = RefusalCode::fixed("read-only");
