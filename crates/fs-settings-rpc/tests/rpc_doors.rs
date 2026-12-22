//! PR-5b: every write port of the settings service asks the SEAT of the connection. The senders - the owner, another person, a
//! bot, runs of the owner under profiles - against `write` (set and remove), `clear`, the profile index, and the instance's
//! `set`, `unset`, `lock`, `unlock`. Only the owner changes anything. And the reading ways (M21, M23): a run READS only what
//! its permit lists and like a bot (a `human_only` key does not exist for it), a bot without a run reads nothing.
//!
//! Pattern: Table-driven test (the senders and the ports are data).

mod doors_senders;
mod support;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use doors_senders::{SENDERS, serve_sender};
use fs_kernel_way::Caller;
use fs_settings::{
    Actor, Coded, Health, InstanceStore, LockChange, MemoryStore, Place, Raw, Scope, SettingCode,
    SettingsStore,
};
use fs_settings_rpc::{OWNER_UNKNOWN, RpcInstanceAdmin, RpcSettingsStore, SettingsService};
use support::{
    Counted, HIDDEN, Noisy, OPEN, Service, code, create, dir, key, keys_and_lines, keys_of,
    log_keys, nobody, serve_on, serve_per, service, text, times,
};

type Answer = Result<(), Coded<SettingCode>>;
type Port = fn(&RpcSettingsStore, &RpcInstanceAdmin) -> Answer;

fn lock_change(reason: &str) -> LockChange {
    LockChange::Lock {
        value: Raw::Bool(false),
        reason: reason.to_owned(),
    }
}

const PORTS: [(&str, Port); 8] = [
    ("replace_index", |s, _| create(s, "work").map(drop)),
    ("write", |s, _| {
        s.write(
            &Scope::General,
            Place::Profile,
            0,
            &key(OPEN),
            Some(&Raw::Bool(false)),
        )
    }),
    ("remove", |s, _| {
        s.write(&Scope::General, Place::Profile, 0, &key(OPEN), None)
    }),
    ("clear", |s, _| s.clear(&Scope::General, 7)),
    ("instance set", |_, a| {
        a.write_instance(&key(OPEN), Some(&Raw::Bool(false)), &nobody())
            .map(drop)
    }),
    ("instance unset", |_, a| {
        a.write_instance(&key(OPEN), None, &nobody()).map(drop)
    }),
    ("instance lock", |_, a| {
        a.write_lock(&key(OPEN), &lock_change("kept"), &nobody())
            .map(drop)
    }),
    ("instance unlock", |_, a| {
        let change = LockChange::Unlock {
            reason: "done".to_owned(),
        };
        a.write_lock(&key(OPEN), &change, &nobody()).map(drop)
    }),
];

/// Everything a write port can change, as one comparable text.
fn state(s: &MemoryStore) -> String {
    format!(
        "{:?} {:?} {:?} {:?} {}",
        s.profile(&Scope::General, Place::Profile, 0).values,
        s.profile(&Scope::General, Place::Profile, 7).values,
        s.index().0,
        s.instance().locks.keys().collect::<Vec<_>>(),
        s.instance_log(None, 100).len(),
    )
}

#[test]
fn every_write_port_with_the_senders() {
    for sender in SENDERS {
        let (tmp, store) = (dir(), MemoryStore::new());
        for profile in [0, 7] {
            store
                .write(
                    &Scope::General,
                    Place::Profile,
                    profile,
                    &key(OPEN),
                    Some(&Raw::Bool(true)),
                )
                .unwrap();
        }
        let s = store.clone();
        let server = serve_sender(&tmp.path().join("f.sock"), sender, move || -> Service {
            service(&s, true)
        });
        let settings = RpcSettingsStore::manage(&server.socket, times());
        let admin = RpcInstanceAdmin::open(&server.socket, "claim", times());
        for (port, call) in PORTS {
            let before = state(&store);
            let answer = call(&settings, &admin);
            let who = sender.name;
            if sender.writes {
                answer.unwrap_or_else(|e| panic!("{who} / {port}: {e:?}"));
                assert_ne!(state(&store), before, "{who} / {port} changed nothing");
            } else {
                let e = answer.expect_err(port);
                assert_eq!(code(&e), "no-right", "{who} / {port}");
                assert_eq!(state(&store), before, "{who} / {port} changed something");
            }
        }
    }
}

/// SM-3: a service that does not know whose it is refuses every row of `PORTS`, for the person who runs it too, says why,
/// and changes nothing.
#[test]
fn without_an_owner_every_write_port_is_refused() {
    let (tmp, store) = (dir(), MemoryStore::new());
    let s = store.clone();
    let server = serve_on(&tmp.path().join("o.sock"), move || {
        let mut svc = service(&s, true);
        svc.actors = Arc::new(|_: &Caller| Actor::Person);
        svc.owner = None;
        svc
    });
    let settings = RpcSettingsStore::manage(&server.socket, times());
    let admin = RpcInstanceAdmin::open(&server.socket, "claim", times());
    for (port, call) in PORTS {
        let before = state(&store);
        let e = call(&settings, &admin).expect_err(port);
        assert_eq!(code(&e), "no-right", "{port}");
        assert_eq!(text(&e, "cause"), Some(OWNER_UNKNOWN), "{port}");
        assert_eq!(state(&store), before, "{port} changed something");
    }
}

/// Both keys in the profile, as instance defaults and so in the log; the hidden one is locked.
fn with_hidden_key() -> MemoryStore {
    let store = MemoryStore::new();
    let raw = Raw::Bool(true);
    for k in [HIDDEN, OPEN] {
        store
            .write(&Scope::General, Place::Profile, 0, &key(k), Some(&raw))
            .unwrap();
        store
            .write_instance(&key(k), Some(&raw), &nobody())
            .unwrap();
    }
    store
        .write_lock(&key(HIDDEN), &lock_change("kept"), &nobody())
        .unwrap();
    store
}

/// M21: `profile`, `instance`, the problems of `health`, `index` and `profile`, and the admin `log`.
#[test]
fn every_reading_way_with_the_senders() {
    for sender in SENDERS {
        let Some(sees) = sender.sees_hidden else {
            continue;
        };
        let (tmp, store) = (dir(), with_hidden_key());
        let s = store.clone();
        let server = serve_sender(&tmp.path().join("r.sock"), sender, move || {
            let mut svc = service(&s, true);
            svc.person = Arc::new(Noisy(s.clone()));
            svc
        });
        let settings = RpcSettingsStore::manage(&server.socket, times());
        let admin = RpcInstanceAdmin::open(&server.socket, "claim", times());
        let who = sender.name;
        // What a list of keys holds: the open key always (the way answered), the hidden one only for who sees it.
        let holds = |way: &str, keys: &[String]| {
            assert!(keys.iter().any(|k| k == OPEN), "{who} / {way}: {keys:?}");
            assert_eq!(
                keys.iter().any(|k| k == HIDDEN),
                sees,
                "{who} / {way}: {keys:?}"
            );
        };

        let profile = settings.profile(&Scope::General, Place::Profile, 0);
        holds("profile", &keys_of(&profile));
        let instance = settings.instance();
        holds("instance values", &keys_of(&instance.values));
        assert_eq!(
            instance.locks.contains_key(&key(HIDDEN)),
            sees,
            "{who} / instance locks"
        );
        holds("admin log", &log_keys(&admin));
        let Health::Defaults(health) = settings.health() else {
            panic!("{who}: the port serves defaults");
        };
        for (way, list) in [
            ("health", health),
            ("index problems", settings.index().1),
            ("profile problems", profile.problems),
        ] {
            let (keys, lines) = keys_and_lines(&list);
            holds(way, &keys);
            assert_eq!(lines > 0, sees, "{who} / {way}: lines");
        }
    }
}

/// M23: every read, the watch and the admin `log` are cleared on the seat BEFORE a port is read.
#[test]
fn no_port_is_read_for_a_seat_that_is_not_cleared() {
    for sender in SENDERS {
        let (tmp, reads) = (dir(), Arc::new(AtomicUsize::new(0)));
        let port = Counted {
            inner: with_hidden_key(),
            reads: reads.clone(),
        };
        let server = serve_sender(&tmp.path().join("m.sock"), sender, move || {
            let port = Arc::new(port);
            let mut svc = SettingsService::new(port.clone(), Some(port));
            svc.catalog = support::catalog();
            svc
        });
        let settings = RpcSettingsStore::manage(&server.socket, times());
        let admin = RpcInstanceAdmin::open(&server.socket, "claim", times());
        let who = sender.name;
        // One call per way; each reads the port exactly if the sender is cleared.
        let ways: [(&str, &dyn Fn()); 6] = [
            ("stamp", &|| {
                let _ = settings.stamp();
            }),
            ("health", &|| drop(settings.health())),
            ("profile", &|| {
                drop(settings.profile(&Scope::General, Place::Profile, 0));
            }),
            ("index", &|| drop(settings.index())),
            ("instance", &|| drop(settings.instance())),
            ("admin log", &|| drop(log_keys(&admin))),
        ];
        for (way, call) in ways {
            let before = reads.load(Ordering::SeqCst);
            call();
            let read = reads.load(Ordering::SeqCst) > before;
            assert_eq!(read, sender.reads, "{who} / {way}");
        }
        match settings.watch(Arc::new(|_| {})) {
            Ok(_) => assert!(sender.watches, "{who} / watch was taken"),
            Err(e) => {
                assert!(!sender.watches, "{who} / watch: {e:?}");
                assert_eq!(code(&e), "no-right", "{who} / watch");
                assert_eq!(text(&e, "key"), Some("change.watch"), "{who} / watch");
            }
        }
    }
}

/// The default service holds no lock right: a person is not an instance administrator by being a person.
#[test]
fn without_a_lock_right_the_instance_layer_is_not_written() {
    let (tmp, store) = (dir(), MemoryStore::new());
    let s = store.clone();
    let server = serve_per(&tmp.path().join("n.sock"), move || {
        let mut svc = service(&s, false);
        svc.actors = Arc::new(|_: &Caller| Actor::Person);
        svc.callers()
    });
    let admin = RpcInstanceAdmin::open(&server.socket, "claim", times());
    let e = admin
        .write_instance(&key(OPEN), Some(&Raw::Bool(true)), &nobody())
        .unwrap_err();
    assert_eq!(code(&e), "no-right");
    assert_eq!(store.instance_log(None, 10), []);
}
