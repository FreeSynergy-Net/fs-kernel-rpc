//! The name of a module and the names that follow from it.
//!
//! Pattern: Value Object.

/// Pattern: Value Object - the contract name of a module (`group`): lower-case letters, digits and inner hyphens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModuleName(&'static str);

impl ModuleName {
    /// The name, checked. Made in a `const`, a wrong name does not compile.
    ///
    /// # Panics
    /// `name` is empty, longer than 40 bytes, starts or ends with a hyphen, or has another byte than `a-z`, `0-9`, `-`
    /// (it becomes a file name).
    #[must_use]
    pub const fn new(name: &'static str) -> Self {
        let bytes = name.as_bytes();
        assert!(
            !bytes.is_empty() && bytes.len() <= 40,
            "a module name has 1 to 40 bytes"
        );
        assert!(
            bytes[0] != b'-' && bytes[bytes.len() - 1] != b'-',
            "a module name has hyphens inside only"
        );
        let mut at = 0;
        while at < bytes.len() {
            assert!(
                matches!(bytes[at], b'a'..=b'z' | b'0'..=b'9' | b'-'),
                "a module name is a-z, 0-9 and hyphens"
            );
            at += 1;
        }
        Self(name)
    }

    /// The name as text, for the edge (a provider key, a file name).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.0
    }

    /// The name of the socket: the module's own, and a sample never takes the file of the real one.
    pub(crate) fn socket(self, sample: bool) -> String {
        if sample {
            format!("{}-sample", self.0)
        } else {
            self.0.to_owned()
        }
    }

    /// The data folder below the data home.
    pub(crate) fn data(self) -> String {
        format!("modules/{}", self.0)
    }
}
