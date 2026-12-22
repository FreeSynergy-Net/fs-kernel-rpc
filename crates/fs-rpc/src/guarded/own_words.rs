//! The words of the wrapper itself, declared like the commands of a module.
//!
//! Pattern: Value Object (the contract's checked set [`Declaration`]) - the ONE place with kind and activity of the four
//! words the wrapper asks a profile for on its own. Every stamp made for them comes from here; a better AS2 word is a
//! one-line change of this data. Deviation: written in code, not read from a file (the wrapper installs no catalog).

use std::sync::LazyLock;

use fs_kernel_interfaces::module::{CommandFacts, Declaration};
use fs_kernel_types::{CheckedName as _, CommandKey, KindName};

use super::{READ_COMMAND, REVERT_COMMAND, START_COMMAND, WATCH_COMMAND};

/// Word, kind, AS2 activity.
const WORDS: [(&str, &str, &str); 4] = [
    (READ_COMMAND, "Form", "View"),
    (WATCH_COMMAND, "Change", "Follow"),
    (REVERT_COMMAND, "Change", "Undo"),
    (START_COMMAND, "Run", "Create"),
];

static OWN: LazyLock<Declaration> = LazyLock::new(|| {
    let facts = WORDS.map(|(key, kind, activity)| {
        let key = CommandKey::parse(key).expect("a word of the wrapper is a command key");
        let kind = KindName::parse(kind).expect("a kind of the wrapper is a kind name");
        CommandFacts::new(key, kind, activity)
    });
    Declaration::of(facts.to_vec()).expect("the words of the wrapper are declared completely")
});

/// The declaration of the wrapper's own words.
pub(super) fn own_words() -> &'static Declaration {
    &OWN
}
