//! The checked names of the contract, made from the literal words of a test.
//!
//! Pattern: Test double (Object Mother) - a test writes a word, the name object is made once and here; a bad word is a broken test.
#![allow(dead_code)]

use fs_kernel_interfaces::decision::{Decide, Ruling};
use fs_kernel_interfaces::module::{
    Allowed, Ask, CommandFacts, Context, Denied, HiddenReason, RightsRules, Verdict,
};
use fs_kernel_interfaces::object::{ObjectRef, Sight};
use fs_kernel_types::{CheckedName as _, CommandKey, KindName};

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

/// The yes of the rights rules.
pub fn yes() -> Verdict {
    Ruling::Yes(Allowed::new())
}

/// The no of the rights rules with `code`.
pub fn no(code: &str) -> Verdict {
    Ruling::No(Denied::parse(code).expect("a reason code"))
}

/// Pattern: Test double - rules that refuse nobody anything and hide nothing.
pub struct AllowAll;

impl<'a> Decide<Ask<'a>> for AllowAll {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, _: &Ask<'a>) -> Verdict {
        yes()
    }
}

impl RightsRules for AllowAll {
    fn hidden(&self, _: &Context, _: &str, _: &str) -> Option<HiddenReason> {
        None
    }
}
