//! What the declaration of a module says about one command, as far as the generic core needs it.
//!
//! Pattern: Value Object.

/// Pattern: Value Object - the two facts of a declared command (`catalog/commands.json`) that make a `Command` out of an
/// invocation: the kind of object it is for and its AS2 activity. The module reads them from its declaration; nothing here
/// reads a file.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CommandFacts {
    /// The kind of object the command is for (the name of its type description).
    pub kind: String,
    /// The AS2 activity type (`Create`, `Update`, `Delete`, `Add`, `Move` ...).
    pub activity: String,
}

impl CommandFacts {
    /// A command for objects of `kind`, as AS2 `activity`.
    #[must_use]
    pub fn new(kind: &str, activity: &str) -> Self {
        Self {
            kind: kind.to_owned(),
            activity: activity.to_owned(),
        }
    }
}
