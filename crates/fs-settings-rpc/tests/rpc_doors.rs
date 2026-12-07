//! PR-5b: every write port of the settings service asks the SEAT of the connection. Four senders - the owner, another person, a
//! bot, a run of the owner under a profile - against `write` (set and remove), `clear`, the profile index, and the instance's
//! `set`, `unset`, `lock`, `unlock`. Only the owner changes anything. And the reading ways (M21): a run READS like a bot, a
//! `human_only` key does not exist for it.
//!
//! Pattern: Table-driven test (the senders and the ports are data).

mod support;

use std::sync::Arc;

use fs_interfaces::object::{Frame, ProfileRef};
use fs_rpc::{Caller, PerConnection};
use fs_settings::{
    Actor, Coded, Health, InstanceStore, LockChange, MemoryStore, Place, Raw, Scope, SettingCode,
    SettingsStore,
};
use fs_settings_rpc::{RpcInstanceAdmin, RpcSettingsStore, SettingsCallers};
use support::{
    HIDDEN, Noisy, OPEN, Server, Service, code, create, dir, key, keys_and_lines, keys_of,
    log_keys, nobody, serve_per, service, times,
};

const OTHER: &str = "4242";
const BOT: &str = "77";

/// Who is on the connection, as the transport and whoever makes the connection would say.
#[derive(Clone, Copy)]
struct Sender {
    name: &'static str,
    /// The caller id the transport names; `None` = the real one (the service's own user).
    id: Option<&'static str>,
    /// The seat is made for a run.
    run: bool,
    writes: bool,
    /// Whether a `human_only` key exists for it; `None`: not held here (reads of another person are not filtered yet).
    sees_hidden: Option<bool>,
}

const SENDERS: [Sender; 4] = [
    Sender {
        name: "owner",
        id: None,
        run: false,
        writes: true,
        sees_hidden: Some(true),
    },
    Sender {
        name: "other person",
        id: Some(OTHER),
        run: false,
        writes: false,
        sees_hidden: None,
    },
    Sender {
        name: "bot",
        id: Some(BOT),
        run: false,
        writes: false,
        sees_hidden: Some(false),
    },
    Sender {
        name: "run of the owner",
        id: None,
        run: true,
        writes: false,
        sees_hidden: Some(false),
    },
];

struct Seated {
    inner: SettingsCallers<dyn SettingsStore, MemoryStore>,
    sender: Sender,
}

impl PerConnection for Seated {
    fn bootstrap(&mut self, real: &Caller) -> capnp::capability::Client {
        let caller = self
            .sender
            .id
            .map_or_else(|| real.clone(), |id| Caller::new(id, None));
        if self.sender.run {
            let ports = self.inner.ports();
            let by = ports.seat(real, None).expect("the owner");
            let run = futures::executor::block_on(ports.start_run(
                &by,
                ProfileRef::named("run").expect("a name"),
                Frame::new("test", "run"),
                fs_types::Utc::from_millis(0),
            ))
            .expect("started");
            return self.inner.connect_run(&caller, &run);
        }
        self.inner.bootstrap(&caller)
    }
}

/// `make()` served to `sender`; `BOT` is the one caller that is not a person.
fn serve_sender(
    socket: &std::path::Path,
    sender: Sender,
    make: impl FnOnce() -> Service + Send + 'static,
) -> Server {
    serve_per(socket, move || {
        let mut svc = make();
        svc.actors = Arc::new(|c: &Caller| {
            if c.id() == BOT {
                Actor::Bot
            } else {
                Actor::Person
            }
        });
        Seated {
            inner: svc.callers(),
            sender,
        }
    })
}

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
fn every_write_port_with_the_four_senders() {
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
        let server = serve_sender(&tmp.path().join("f.sock"), sender, move || {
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
