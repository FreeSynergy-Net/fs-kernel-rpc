//! A log entry for the tests.
//!
//! Pattern: Object Mother (one ready-made `Activity`, the caller changes what matters to it).

use fs_objects::Activity;

pub(crate) const ID: &str = "01890000-0000-7000-8000-000000000001";
pub(crate) const OBJECT: &str = "01890000-0000-7000-8000-0000000000aa";

pub(crate) fn activity(kind: &str, revision: u64) -> Activity {
    serde_json::from_value(serde_json::json!({
        "id": ID,
        "kind": kind,
        "object": OBJECT,
        "actor": "urn:actor",
        "at": "2026-01-02T03:04:05.678Z",
        "payload": {},
        "synced": false,
        "origin": { "program": "prog", "instance": "inst", "device": "dev" },
        "revision": revision,
    }))
    .expect("a valid activity")
}
