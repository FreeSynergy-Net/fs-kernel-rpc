//! A word of the command line that is a service's own.
//!
//! Pattern: Value Object - it can never be a word of the shell.

/// The words the shell and `fs_rpc::ServerOptions` read; no service gives one another meaning.
const SHELL: &[&str] = &[
    "--socket",
    "--data",
    "--sample",
    "--help",
    "--actor",
    "--instance",
    "--facet",
];

/// Pattern: Value Object - a switch without a value, like `--instance-layer`. The service takes it out of the words
/// ([`Words::take`](crate::Words::take)) BEFORE [`serve`](crate::serve); one it does not take is an unknown argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Switch(&'static str);

impl Switch {
    /// The switch, checked. Made in a `const`, a wrong one does not compile.
    ///
    /// # Panics
    /// `word` does not start with `--`, has nothing after it, holds a `=`, or is a word of the shell.
    #[must_use]
    pub const fn new(word: &'static str) -> Self {
        let bytes = word.as_bytes();
        assert!(
            bytes.len() > 2 && bytes[0] == b'-' && bytes[1] == b'-',
            "a switch starts with --"
        );
        let mut at = 0;
        while at < bytes.len() {
            assert!(bytes[at] != b'=', "a switch has no value");
            at += 1;
        }
        let mut at = 0;
        while at < SHELL.len() {
            assert!(!same(bytes, SHELL[at].as_bytes()), "a word of the shell");
            at += 1;
        }
        Self(word)
    }

    pub(crate) fn word(self) -> &'static str {
        self.0
    }
}

const fn same(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut at = 0;
    while at < a.len() {
        if a[at] != b[at] {
            return false;
        }
        at += 1;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::{SHELL, Switch};

    #[test]
    fn no_service_takes_a_word_of_the_shell() {
        for word in SHELL.iter().copied().chain(["-x", "--", "--a=b"]) {
            assert!(
                std::panic::catch_unwind(|| Switch::new(word)).is_err(),
                "{word}"
            );
        }
        assert_eq!(Switch::new("--instance-layer").word(), "--instance-layer");
    }
}
