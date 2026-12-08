//! The rows of the form `fields-in-groups@1.0.0` of the settings module, and the words of the module for what the store says.
//!
//! Pattern: Adapter - `fs_settings` values and codes to the values (`Value`, `Refusal`) of the module contract; no storage here.
//! Texts are no sentences: the label and the hint are the MF2 keys of the declaration (`setting-label-...`, `setting-about-...`).

use fs_interfaces::module::{RecordView, Refusal, Value as Field};
use fs_kernel_decision::{Reasons, Why};
use fs_settings::{Coded, Declaration, Effective, Kind, SettingCode, SettingWhy, Value, keys};
use fs_types::BasicValue;
use fs_types::coded::Param;
use fs_types::contract_name::CheckedName;

/// The form this module serves.
pub const FORM: &str = "fields-in-groups";

/// What a refusal of the contract is made of: the bare kind, its status and a code.
pub(crate) fn refuse(kind: &str, status: u16, detail: &str) -> Refusal {
    let mut r = Refusal::default();
    kind.clone_into(&mut r.kind);
    r.status = status;
    detail.clone_into(&mut r.detail);
    r
}

/// The reason code of a lock; its detail carries the reason of the lock behind it.
const LOCKED: &str = "settings.locked";

/// The refusal of a no of the write rules, as they say it: the word and status of its problem kind, the reason code as detail.
fn refusal(kind: &str, status: u16, code: &str, lock_reason: Option<&str>) -> Refusal {
    match lock_reason.filter(|_| code == LOCKED) {
        Some(reason) => refuse(kind, status, &format!("{code}: {reason}")),
        None => refuse(kind, status, code),
    }
}

/// The first no of the chain (lock before global-only before the value); `lock_reason` is the one of the lock in force.
pub(crate) fn refusal_of_ruling(no: &Reasons<SettingWhy>, lock_reason: Option<&str>) -> Refusal {
    no.iter().next().map_or_else(
        || refusal("forbidden", 403, "settings.no-right", None),
        |why| {
            let kind = why.kind();
            let status = kind.status().code();
            refusal(kind.key(), status, why.code().as_str(), lock_reason)
        },
    )
}

/// A code of the store (the write asks again, and the store itself refuses) in the same words as the rules; an unknown key is
/// an unknown record, a store that cannot write is `internal`.
pub(crate) fn refusal_of(code: &Coded<SettingCode>) -> Refusal {
    let reason = code.params().find_map(|(name, value)| match value {
        Param::Text(text) if name == keys::REASON => Some(text.as_str()),
        _ => None,
    });
    match code.code() {
        SettingCode::Locked => refusal("forbidden", 403, LOCKED, reason),
        SettingCode::GlobalOnly => refusal("forbidden", 403, "settings.global-only", None),
        SettingCode::NoRight => refusal("forbidden", 403, "settings.no-right", None),
        SettingCode::NotDeclared => refuse("unknown-record", 404, "no such setting"),
        SettingCode::WrongType
        | SettingCode::OutOfRange
        | SettingCode::UnknownChoice
        | SettingCode::BadLanguage
        | SettingCode::BadZone
        | SettingCode::TextTooLong => refusal("invalid", 422, "settings.does-not-fit", None),
        _ => refuse("internal", 500, "store"),
    }
}

/// The text of a value as a form shows it (`true`/`false`, a number, a word).
pub(crate) fn text_of(v: &Value) -> String {
    match v {
        Value::Flag(b) => b.to_string(),
        Value::Whole(n) => n.to_string(),
        Value::Choice(s) | Value::Text(s) => s.clone(),
        Value::Language(l) => l.canonical(),
        Value::Zone(z) => z.canonical(),
    }
}

fn kind_word(kind: &Kind) -> &'static str {
    match kind {
        Kind::Flag => "flag",
        Kind::Whole { .. } => "whole",
        Kind::Choice { .. } => "choice",
        Kind::Language => "language",
        Kind::Text { .. } => "text",
        _ => "other",
    }
}

/// The record of one setting: id = the key; the fields of `fields-in-groups@1.0.0`.
pub(crate) fn row(d: &Declaration, e: &Effective, order: usize, may: &[String]) -> RecordView {
    let mut v = RecordView::default();
    d.key.as_str().clone_into(&mut v.id);
    v.may = may.to_vec();
    let mut put = |path: &str, text: String| v.values.push(Field::new(path, &text));
    put("label", d.label_key());
    let kind = Kind::from(&d.kind);
    put("basic", kind_word(&kind).to_owned());
    put("value", text_of(&e.value));
    put("group", d.group.as_str().to_owned());
    put("hint", d.about_key());
    put("default", text_of(&d.default));
    put("layer", e.from.as_str().to_owned());
    put("locked", e.lock.is_some().to_string());
    put("order", order.to_string());
    if let Some(lock) = &e.lock {
        put("lock-reason", lock.reason.clone());
    }
    match &kind {
        Kind::Choice { keys: list } => put("choices", list.join(",")),
        Kind::Whole { min, max } => {
            put("min", min.to_string());
            put("max", max.to_string());
        }
        _ => {}
    }
    v
}
