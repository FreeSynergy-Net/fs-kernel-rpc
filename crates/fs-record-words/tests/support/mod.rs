//! Pattern: Object Mother (the sheet-only kind `Note`, the stamped asks and the helpers the kit rows share).
#![allow(clippy::result_large_err, dead_code, unused_imports)]

use std::future::Future;
use std::pin::pin;
use std::task::{Context as Poll, Waker};

use fs_kernel_interfaces::module::{
    Actor, Applied, Caller, ChangeRef, Context, Refusal, RevisionToken, Value,
};
use fs_kernel_interfaces::object::{
    CheckedName, Command, CommandKey, ConditionSpec, KindName, Reply, Stamped,
};
use fs_kernel_types::{BasicType, BasicValue, FieldDescription, TypeDescription, Utc};
use fs_record_words::{Fields, MemoryUnit, RecordUnit, ResolvedKind, Stored, Write, record_words};

pub fn now<T>(future: impl Future<Output = T>) -> T {
    match pin!(future).poll(&mut Poll::from_waker(Waker::noop())) {
        std::task::Poll::Ready(done) => done,
        std::task::Poll::Pending => panic!("a word on the memory unit never waits"),
    }
}

pub fn who(actor: Actor) -> Context {
    let caller = Caller::Connection {
        system_id: "1000".into(),
        system_name: None,
    };
    let person = fs_kernel_types::PersonRef {
        id: fs_kernel_types::Reference::parse("https://example.net/people/ada").unwrap(),
        art: fs_kernel_types::PersonArt::Person,
        abzug: None,
    };
    Context::from_connection(caller, actor, person)
}

pub fn spec(kind: &str, args: &[(&str, &str)], parts: Vec<ConditionSpec>) -> ConditionSpec {
    let mut s = ConditionSpec::default();
    s.kind = kind.into();
    s.args = args.iter().map(|(p, t)| Value::new(p, t)).collect();
    s.parts = parts;
    s
}

/// A sheet-only kind: no module code, only data.
pub fn note() -> ResolvedKind {
    let description = TypeDescription::new("Note", "notes", "as2:Note", "Note")
        .field(FieldDescription::new("title", BasicType::Text).required())
        .field(FieldDescription::new("servings", BasicType::Integer))
        .field(FieldDescription::new("locked", BasicType::Text))
        .field(
            FieldDescription::new("steps", BasicType::Reference)
                .multiple()
                .target("Note"),
        );
    let mut kind = ResolvedKind::new(description).owning("steps");
    for word in ["create", "update", "delete", "restore", "purge"] {
        kind = kind.joining(word);
    }
    kind
}

pub struct Ask<'a> {
    command: &'a str,
    record: Option<&'a str>,
    args: Vec<(&'a str, &'a str)>,
    expect: Option<&'a str>,
    actor: Actor,
}

pub fn ask(command: &str) -> Ask<'_> {
    Ask {
        command,
        record: None,
        args: Vec::new(),
        expect: None,
        actor: Actor::Person,
    }
}

impl<'a> Ask<'a> {
    pub fn on(mut self, id: &'a str) -> Self {
        self.record = Some(id);
        self
    }
    pub fn arg(mut self, path: &'a str, text: &'a str) -> Self {
        self.args.push((path, text));
        self
    }
    pub fn expecting(mut self, revision: &'a str) -> Self {
        self.expect = Some(revision);
        self
    }
    pub fn by(mut self, actor: Actor) -> Self {
        self.actor = actor;
        self
    }
    pub fn stamped(&self) -> Stamped {
        let key = CommandKey::parse(self.command).expect("a command key");
        let mut command = Command::new(KindName::parse("Note").unwrap(), "Update", &key);
        for (path, text) in &self.args {
            command = command.arg(path, text);
        }
        if let Some(id) = self.record {
            command = command.on(id);
        }
        command.what.expect = self.expect.and_then(RevisionToken::from_wire_text);
        command.stamped_by_connection(who(self.actor), Utc::from_millis(0))
    }
    /// Run the word named after the last part of the command (`note.create` -> `create`).
    pub fn run_on<U: RecordUnit + ?Sized + 'static>(
        &self,
        kind: &ResolvedKind,
        unit: &U,
    ) -> Result<Applied, Refusal> {
        let key = self
            .command
            .rsplit_once('.')
            .map_or(self.command, |(_, w)| w);
        let words = record_words::<U>();
        let word = words.iter().find(|w| w.key() == key).expect("a word");
        now(word.run(kind, unit, &self.stamped()))
    }
}

pub fn run(kind: &ResolvedKind, unit: &MemoryUnit, asked: &Ask<'_>) -> Result<Applied, Refusal> {
    asked.run_on(kind, unit)
}

pub fn created(kind: &ResolvedKind, unit: &MemoryUnit, title: &str) -> Applied {
    run(kind, unit, &ask("note.create").arg("title", title)).expect("a create")
}

/// The revision of the record as the caller saw it.
pub fn seen(unit: &MemoryUnit, id: &str) -> String {
    stored(unit, id).expect("there").revision
}

pub fn stored(unit: &MemoryUnit, id: &str) -> Option<Stored> {
    now(unit.get(id)).expect("the unit answers")
}

/// A kind that `extends` a base: the inherited `id` is required and read-only (the host sets it), like the sheets the blueprint emits.
pub fn extending() -> ResolvedKind {
    let description = TypeDescription::new("Contact", "contacts", "as2:Profile", "Profile")
        .field(
            FieldDescription::new("id", BasicType::Reference)
                .required()
                .read_only(),
        )
        .field(FieldDescription::new("name", BasicType::Text).required());
    let mut kind = ResolvedKind::new(description);
    for word in ["create", "update", "delete", "restore", "purge"] {
        kind = kind.joining(word);
    }
    kind
}

/// `extending()` plus a required read-only field that only natives write (not made by the store).
pub fn extending_with_describes() -> ResolvedKind {
    let description = TypeDescription::new("Contact", "contacts", "as2:Profile", "Profile")
        .field(
            FieldDescription::new("id", BasicType::Reference)
                .required()
                .read_only(),
        )
        .field(FieldDescription::new("name", BasicType::Text).required())
        .field(
            FieldDescription::new("describes", BasicType::Reference)
                .required()
                .read_only(),
        );
    let mut kind = ResolvedKind::new(description);
    for word in ["create", "update", "delete", "restore", "purge"] {
        kind = kind.joining(word);
    }
    kind
}
