//! A port whose every problem list names the human-only key and the open one.
//!
//! Pattern: Test double (a `SettingsStore` over a memory store with noisy problem lists).
#![allow(dead_code)]

use fs_settings::{
    Coded, Health, IndexFn, Instance, MemoryStore, Place, ProfileSet, Raw, Scope, SettingCode,
    SettingKey, SettingsStore, Snapshot, Stamp,
};

use super::{HIDDEN, OPEN, text};

fn noise() -> Vec<Coded<SettingCode>> {
    [HIDDEN, OPEN]
        .map(|k| {
            Coded::new(SettingCode::WriteFailed)
                .with_text("key", k)
                .with_number("line", 7)
        })
        .to_vec()
}

/// The keys a problem list names, and how many of its problems carry a line.
pub fn keys_and_lines(list: &[Coded<SettingCode>]) -> (Vec<String>, usize) {
    let keys = list
        .iter()
        .filter_map(|p| text(p, "key"))
        .map(str::to_owned)
        .collect();
    let lines = list
        .iter()
        .filter(|p| p.params().any(|(k, _)| k == "line"))
        .count();
    (keys, lines)
}

/// A port whose every problem list names both keys, with a line.
pub struct Noisy(pub MemoryStore);

impl SettingsStore for Noisy {
    fn stamp(&self) -> Stamp {
        self.0.stamp()
    }
    fn health(&self) -> Health {
        Health::Defaults(noise())
    }
    fn program_rules(&self) -> fs_settings::ProgramRules {
        self.0.program_rules()
    }
    fn instance(&self) -> Instance {
        self.0.instance()
    }
    fn profile(&self, s: &Scope, p: Place, id: u64) -> Snapshot {
        Snapshot {
            problems: noise(),
            ..self.0.profile(s, p, id)
        }
    }
    fn write(
        &self,
        s: &Scope,
        p: Place,
        id: u64,
        k: &SettingKey,
        r: Option<&Raw>,
    ) -> Result<(), Coded<SettingCode>> {
        self.0.write(s, p, id, k, r)
    }
    fn clear(&self, s: &Scope, id: u64) -> Result<(), Coded<SettingCode>> {
        self.0.clear(s, id)
    }
    fn index(&self) -> (ProfileSet<u64>, Vec<Coded<SettingCode>>) {
        (self.0.index().0, noise())
    }
    fn update_index(&self, f: &mut IndexFn<'_>) -> Result<ProfileSet<u64>, Coded<SettingCode>> {
        self.0.update_index(f)
    }
}
