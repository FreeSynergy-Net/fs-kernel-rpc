//! W-1: a change of the settings module goes through the write rules, in the scope the module was opened for.
//!
//! Pattern: none (tests).

mod module_support;

use fs_rpc::Guarded;
use fs_settings::{
    MemoryStore, Place, ProgramName, ProgramRule, ProgramRules, Raw, Scope, SettingsStore,
    WriteScope,
};
use module_support::{PINNED, WEEK, Wrote, connect, core, invoke, key, lock_pinned, ports, run};

fn tasks() -> ProgramName {
    ProgramName::new("tasks").unwrap()
}

/// What the store holds of `record` for everybody and for the program.
fn held(store: &MemoryStore, record: &str) -> (Option<Raw>, Option<Raw>) {
    let of = |scope: &Scope| {
        let values = store.profile(scope, Place::Profile, 0).values;
        values.get(&key(record)).cloned()
    };
    (of(&Scope::General), of(&Scope::Program(tasks())))
}

fn global_only(store: &MemoryStore) {
    store.set_program_rules(ProgramRules::default().with(key(WEEK), ProgramRule::GlobalOnly));
}

/// One `value.set` of the owner on the module opened for `scope` (`None`: as `new` makes it).
fn set(store: &MemoryStore, scope: Option<WriteScope>, record: &str, value: &str) -> Wrote {
    run(async {
        let module = match scope {
            Some(scope) => core(store).writing(scope),
            None => core(store),
        };
        let mut g = Guarded::new(module, ports());
        let me = connect(&mut g, "person");
        invoke(&me, "value.set", record, &[("value", value)]).await
    })
}

fn said(w: &Wrote) -> (u16, &str, &str) {
    (w.status, w.kind.as_str(), w.detail.as_str())
}

#[test]
fn locked_is_passed_on_with_the_reason_of_the_lock() {
    for scope in [None, Some(WriteScope::Global)] {
        let store = MemoryStore::new();
        lock_pinned(&store);
        let r = set(&store, scope, PINNED, "false");
        assert_eq!(
            said(&r),
            (403, "form-source-forbidden", "settings.locked: house rule")
        );
        assert_eq!(held(&store, PINNED), (None, None));
    }
}

#[test]
fn global_only_refuses_the_program_and_not_the_settings_program() {
    let store = MemoryStore::new();
    global_only(&store);
    let r = set(&store, None, WEEK, "4");
    assert_eq!(
        said(&r),
        (403, "form-source-forbidden", "settings.global-only")
    );
    assert_eq!(held(&store, WEEK), (None, None));
    let r = set(&store, Some(WriteScope::Global), WEEK, "4");
    assert!(!r.failed, "{r:?}");
    assert_eq!(held(&store, WEEK), (Some(Raw::Int(4)), None));
}

#[test]
fn a_value_that_does_not_fit_is_passed_on() {
    for value in ["9", "x"] {
        let store = MemoryStore::new();
        let r = set(&store, None, WEEK, value);
        assert_eq!(
            said(&r),
            (422, "form-source-invalid", "settings.does-not-fit"),
            "{value}"
        );
        assert_eq!(held(&store, WEEK), (None, None));
    }
}

#[test]
fn the_scope_is_the_one_the_module_was_opened_for() {
    let store = MemoryStore::new();
    assert!(!set(&store, None, WEEK, "3").failed);
    assert_eq!(held(&store, WEEK), (None, Some(Raw::Int(3))), "own program");
    // a global change is for everybody and takes the program's own value away
    assert!(!set(&store, Some(WriteScope::Global), WEEK, "5").failed);
    assert_eq!(held(&store, WEEK), (Some(Raw::Int(5)), None));
    let other = WriteScope::Program(ProgramName::new("board").unwrap());
    let r = set(&store, Some(other), WEEK, "2");
    assert_eq!(
        said(&r),
        (403, "form-source-forbidden", "settings.no-right")
    );
    assert_eq!(held(&store, WEEK), (Some(Raw::Int(5)), None));
}
