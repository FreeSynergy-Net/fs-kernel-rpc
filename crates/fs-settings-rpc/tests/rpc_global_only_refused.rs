//! The person's program rules are held at the door of the contract `settings`, which cannot carry them to the client.
//!
//! Pattern: none (tests).

mod support;

use fs_settings::{MemoryStore, Place, ProgramRule, ProgramRules, Raw, Scope, SettingsStore};
use fs_settings_rpc::RpcSettingsStore;
use support::{code, dir, key, person, program, times};

#[test]
fn a_program_neither_writes_nor_counts_a_global_only_value() {
    let d = dir();
    let store = MemoryStore::new();
    let server = person(&d.path().join("s.sock"), &store, false);
    let c = RpcSettingsStore::open(&server.socket, &program("tasks"), times());
    let (own, k) = (
        Scope::Program(program("tasks")),
        key("program.tasks.week-start"),
    );
    let three = Raw::Int(3);
    let read = |scope: &Scope| {
        c.stamp();
        c.profile(scope, Place::Profile, 0).values.get(&k).cloned()
    };
    c.write(&own, Place::Profile, 0, &k, Some(&three)).unwrap();
    assert_eq!(read(&own), Some(three.clone()));

    store.set_program_rules(ProgramRules::default().with(k.clone(), ProgramRule::GlobalOnly));
    assert_eq!(read(&own), None, "stored, but not handed to the program");
    assert_eq!(
        store.profile(&own, Place::Profile, 0).values.get(&k),
        Some(&three),
        "kept"
    );
    let refused = c
        .write(&own, Place::Profile, 0, &k, Some(&Raw::Int(5)))
        .unwrap_err();
    assert_eq!(code(&refused), "global-only");
    assert_eq!(
        store.profile(&own, Place::Profile, 0).values.get(&k),
        Some(&three)
    );
    // for everybody it may be changed, and the program's own value may be taken away
    c.write(&Scope::General, Place::Profile, 0, &k, Some(&Raw::Int(5)))
        .unwrap();
    assert_eq!(read(&Scope::General), Some(Raw::Int(5)));
    c.write(&own, Place::Profile, 0, &k, None).unwrap();
    assert!(store.profile(&own, Place::Profile, 0).values.is_empty());

    store.set_program_rules(ProgramRules::default());
    c.write(&own, Place::Profile, 0, &k, Some(&three)).unwrap();
    assert_eq!(read(&own), Some(three));
}
