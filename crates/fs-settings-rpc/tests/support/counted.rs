//! A port that counts how often it is READ.
//!
//! Pattern: Test double (Spy over a memory store).
#![allow(dead_code)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use fs_settings::{
    Coded, Health, IndexFn, Instance, InstanceLogEntry, InstanceStore, LockChange, MemoryStore,
    Place, ProfileSet, Raw, Scope, SettingCode, SettingKey, SettingsStore, Snapshot, Stamp, Stampd,
};

#[derive(Clone)]
pub struct Counted {
    pub inner: MemoryStore,
    pub reads: Arc<AtomicUsize>,
}

impl Counted {
    fn read(&self) -> &MemoryStore {
        self.reads.fetch_add(1, Ordering::SeqCst);
        &self.inner
    }
}

impl SettingsStore for Counted {
    fn stamp(&self) -> Stamp {
        self.read().stamp()
    }
    fn health(&self) -> Health {
        self.read().health()
    }
    fn program_rules(&self) -> fs_settings::ProgramRules {
        self.read().program_rules()
    }
    fn instance(&self) -> Instance {
        self.read().instance()
    }
    fn profile(&self, s: &Scope, p: Place, id: u64) -> Snapshot {
        self.read().profile(s, p, id)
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
        self.read().index()
    }
    fn update_index(&self, f: &mut IndexFn<'_>) -> Result<ProfileSet<u64>, Coded<SettingCode>> {
        self.inner.update_index(f)
    }
}

impl InstanceStore for Counted {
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
    fn instance_log(&self, after: Option<fs_types::ObjectId>, size: u32) -> Vec<InstanceLogEntry> {
        self.read().instance_log(after, size)
    }
}
