//! Pattern: Object Mother (the `Note` with the shared words joined, and the helpers the rows of clone, link and archive share).
#![allow(clippy::result_large_err, dead_code, unused_imports)]

use fs_record_words::{Fields, ResolvedKind};
use fs_types::{BasicType, FieldDescription};

use crate::support::note;

pub const SRC: &str = "urn:memory:s1";

pub fn f(rows: &[(&str, &[&str])]) -> Fields {
    rows.iter()
        .map(|(k, v)| ((*k).into(), v.iter().map(|t| (*t).into()).collect()))
        .collect()
}

/// A `Note` that also has an audience and a list of related records, and joined the shared words.
pub fn shared() -> ResolvedKind {
    let description = note()
        .description()
        .clone()
        .field(FieldDescription::new("audience", BasicType::Text))
        .field(
            FieldDescription::new("related", BasicType::Reference)
                .multiple()
                .target("Note"),
        );
    let mut kind = ResolvedKind::new(description)
        .owning("steps")
        .linking("related")
        .keeping_secret("locked")
        .rederiving("audience");
    for word in [
        "create",
        "update",
        "delete",
        "restore",
        "purge",
        "clone",
        "link",
        "unlink",
        "archive",
        "unarchive",
    ] {
        kind = kind.joining(word);
    }
    kind
}
