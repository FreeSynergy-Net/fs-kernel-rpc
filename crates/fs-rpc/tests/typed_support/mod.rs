//! The checked names of the contract, made from the literal words of a test.
//!
//! Pattern: Test double (Object Mother) - a test writes a word, the name object is made once and here; a bad word is a broken test.
#![allow(dead_code)]

use fs_interfaces::module::CommandFacts;
use fs_interfaces::object::{ObjectRef, Sight};
use fs_types::{CheckedName as _, CommandKey, KindName};

/// The kind name of `word`.
pub fn kind(word: &str) -> KindName {
    KindName::parse(word).expect("a kind name")
}

/// The command key of `word`.
pub fn key(word: &str) -> CommandKey {
    CommandKey::parse(word).expect("a command key")
}

/// The command keys of `words`.
pub fn keys<'a>(words: impl IntoIterator<Item = &'a str>) -> Vec<CommandKey> {
    words.into_iter().map(key).collect()
}

/// The facts of the command `word` of the kind `of`.
pub fn facts(word: &str, of: &str, activity: &str) -> CommandFacts {
    CommandFacts::new(key(word), kind(of), activity)
}

/// The sight of the record `id` of the kind `of`, for `proof_word`.
pub fn sight(of: &str, id: &str, proof_word: &str) -> Sight {
    Sight::new(&ObjectRef::new(kind(of), id), proof_word).expect("a sight")
}
