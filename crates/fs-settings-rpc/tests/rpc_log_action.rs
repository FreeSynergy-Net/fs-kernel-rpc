//! The log is an audit trail: an action word the contract does not know is refused, never sent as another action.

mod support;

use std::sync::Arc;

use fs_settings::{
    Health, Instance, InstanceLogEntry, InstanceStore, LockChange, MemoryStore, Place, ProfileSet,
    Raw, Scope, SettingCode, SettingKey, SettingsStore, Snapshot, Stamp, Stampd,
};
use fs_settings_rpc::SettingsService;
use fs_types::{ObjectId, Utc};
use support::{Coded, IndexFn, admin, code, dir, key, serve_on, text};

/// An instance port whose log holds ONE line with the action `word` (everything else is the memory store).
struct OneLine {
    inner: MemoryStore,
    word: &'static str,
}

impl SettingsStore for OneLine {
    fn stamp(&self) -> Stamp {
        self.inner.stamp()
    }
    fn health(&self) -> Health {
        self.inner.health()
    }
    fn program_rules(&self) -> fs_settings::ProgramRules {
        self.inner.program_rules()
    }
    fn instance(&self) -> Instance {
        self.inner.instance()
    }
    fn profile(&self, s: &Scope, p: Place, id: u64) -> Snapshot {
        self.inner.profile(s, p, id)
    }
    fn write(
        &self,
        s: &Scope,
        p: Place,
        id: u64,
        k: &SettingKey,
        r: Option<&Raw>,
    ) -> Result<(), Coded<SettingCode>> {
        self.inner.write(s, p, id, k, r)
    }
    fn clear(&self, s: &Scope, id: u64) -> Result<(), Coded<SettingCode>> {
        self.inner.clear(s, id)
    }
    fn index(&self) -> (ProfileSet<u64>, Vec<Coded<SettingCode>>) {
        self.inner.index()
    }
    fn update_index(&self, f: &mut IndexFn<'_>) -> Result<ProfileSet<u64>, Coded<SettingCode>> {
        self.inner.update_index(f)
    }
}

impl InstanceStore for OneLine {
    fn write_instance(
        &self,
        k: &SettingKey,
        r: Option<&Raw>,
        who: &Stampd,
    ) -> Result<bool, Coded<SettingCode>> {
        self.inner.write_instance(k, r, who)
    }
    fn write_lock(
        &self,
        k: &SettingKey,
        c: &LockChange,
        who: &Stampd,
    ) -> Result<bool, Coded<SettingCode>> {
        self.inner.write_lock(k, c, who)
    }
    fn instance_log(&self, after: Option<ObjectId>, _: u32) -> Vec<InstanceLogEntry> {
        if after.is_some() {
            return Vec::new();
        }
        vec![InstanceLogEntry {
            id: ObjectId([7; 16]),
            at: Utc::from_millis(1),
            by: "urn:fs:os-user:1".to_owned(),
            os_user: None,
            action: self.word,
            key: key("fs.look.style"),
            reason: None,
            old: None,
            new: None,
        }]
    }
}

/// The page a person reads from a service whose log line carries `word`.
fn read(word: &'static str) -> Result<Vec<&'static str>, Coded<SettingCode>> {
    let d = dir();
    let server = serve_on(&d.path().join("s"), move || {
        let inner = MemoryStore::new();
        let person: Arc<dyn SettingsStore> = Arc::new(inner.clone());
        SettingsService::new_os_user_is_person(person, Some(Arc::new(OneLine { inner, word })))
    });
    let page = admin(&server).instance_log_page(None, 10)?;
    Ok(page.lines.iter().map(|l| l.action).collect())
}

#[test]
fn the_four_known_action_words_arrive_as_they_are() {
    for word in ["set", "clear", "lock", "unlock"] {
        assert_eq!(read(word).unwrap(), [word]);
    }
}

#[test]
fn an_unknown_action_word_is_an_error_and_never_another_action() {
    for word in ["purge", "", "Set"] {
        let e = read(word).unwrap_err();
        assert_eq!(
            (code(&e), text(&e, "cause"), text(&e, "kind")),
            ("store-broken", Some("wire"), Some("log-action")),
            "{word:?}"
        );
    }
}
