//! Pattern: Object Mother (the `Note` with the shared words joined, and the helpers the rows of clone, link and archive share).
#![allow(clippy::result_large_err, dead_code, unused_imports)]

use fs_kernel_types::{BasicType, FieldDescription};
use fs_record_words::{Fields, ResolvedKind};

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

pub fn unit_with_source() -> fs_record_words::MemoryUnit {
    let unit = fs_record_words::MemoryUnit::new();
    unit.seed("urn:memory:p1", f(&[("title", &["Step one"])]));
    unit.seed(
        "urn:memory:p2",
        f(&[("title", &["Step two"]), ("locked", &["pin"])]),
    );
    unit.seed(
        SRC,
        f(&[
            ("title", &["Soup"]),
            ("servings", &["4"]),
            ("locked", &["hunter2"]),
            ("audience", &["everyone"]),
            ("steps", &["urn:memory:p1", "urn:memory:p2"]),
            ("related", &["urn:memory:other"]),
        ]),
    );
    unit
}

pub fn clone_of(
    kind: &ResolvedKind,
    unit: &fs_record_words::MemoryUnit,
) -> Result<fs_kernel_interfaces::module::Applied, fs_kernel_interfaces::module::Refusal> {
    crate::support::run(kind, unit, &crate::support::ask("note.clone").on(SRC))
}
