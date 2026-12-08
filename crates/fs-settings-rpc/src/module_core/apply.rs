//! The changing half of [`SettingsCore`]: `value.set`, `value.reset`, and the refused `revert`.
//!
//! Pattern: Template Method (steps) - the `ModuleCore` steps of `SettingsCore`; the order check -> change -> report stands in
//! `fs_rpc::Guarded`. A child of `module_core`, so the fields of the module stay private to it.

use fs_interfaces::module::{
    Applied, ClearedRevert, Context, Invocation, ModuleCore, Refusal, StepRef,
};
use fs_interfaces::object::Stamped;
use fs_kernel_decision::Ruling;
use fs_settings::{NewValue, SettingKey, Settings, SettingsStore, Surface, WriteAsk, WriteScope};
use fs_types::Utc;
use fs_types::value_kind::Written;

use super::{RESET, SET, SettingsCore};
use crate::module_rows::{refusal_of, refusal_of_ruling, refuse};

impl<S: SettingsStore + 'static> SettingsCore<S> {
    /// `value.set` (`text` = `Some`) or `value.reset` in `scope`: the write rules are asked once (`Surface::writable`), their yes
    /// is the only thing the write takes (`save_writable`), their no is passed on as they say it.
    fn save(
        settings: &Settings,
        who: &Context,
        scope: &WriteScope,
        key: &SettingKey,
        text: Option<&str>,
        set: bool,
    ) -> Result<Applied, Refusal> {
        let unknown = || refuse("unknown-record", 404, "no such setting");
        settings.refresh();
        let surface = Surface::of(settings, who);
        let written = text.map(Written::new);
        let change = written.as_ref().map_or(NewValue::Reset, NewValue::Set);
        let go = match surface.writable(&WriteAsk::change(key, scope, change)) {
            Ruling::Yes(go) => go,
            Ruling::No(no) => {
                let lock = surface.get(key).ok().and_then(|e| e.lock);
                return Err(refusal_of_ruling(
                    &no,
                    lock.as_ref().map(|l| l.reason.as_str()),
                ));
            }
            // a key this actor does not see; and no write on anything that is not a yes
            Ruling::Nothing => return Err(unknown()),
            Ruling::NotYet(_) => return Err(refuse("forbidden", 403, "settings.no-right")),
        };
        surface.save_writable(go).map_err(|c| refusal_of(&c))?;
        let mut done = Applied::default();
        key.as_str().clone_into(&mut done.record);
        (if set { "set" } else { "reset" }).clone_into(&mut done.text);
        Ok(done)
    }

    /// The key of the record a command is about: ONLY the record (the rules decide by the record, so a key in an argument could pass them by).
    fn key_of(command: &Invocation) -> Result<SettingKey, Refusal> {
        let bad = || refuse("bad-arguments", 400, "a setting is named by its record");
        let record = command.record.as_deref().filter(|r| !r.is_empty());
        let key = SettingKey::parse(record.ok_or_else(bad)?)
            .map_err(|_| refuse("unknown-record", 404, "no such setting"))?;
        Ok(key)
    }

    /// The arguments: `value` (only at `value.set`), `key` and `program` may repeat what the record and the module already say.
    fn text_arg<'a>(&self, command: &'a Invocation, set: bool) -> Result<Option<&'a str>, Refusal> {
        let (mut text, record) = (None, command.record.as_deref());
        for a in &command.args {
            let ok = match a.path.as_str() {
                "value" if set && text.is_none() => {
                    text = Some(a.text.as_str());
                    true
                }
                "key" => Some(a.text.as_str()) == record,
                "program" => a.text == self.settings.program().as_str(),
                _ => false,
            };
            if !ok {
                return Err(refuse("bad-arguments", 400, "unknown or doubled argument"));
            }
        }
        if set && text.is_none() {
            return Err(refuse("bad-arguments", 400, "value is required"));
        }
        Ok(text)
    }
}

impl<S: SettingsStore + 'static> ModuleCore for SettingsCore<S> {
    async fn apply(&self, stamped: &Stamped) -> Result<Applied, Refusal> {
        let (cx, asked) = (stamped.who(), &stamped.command().what);
        let (set, reset) = (asked.command == SET, asked.command == RESET);
        if !set && !reset {
            return Err(refuse("unknown-command", 404, "no such command"));
        }
        let key = Self::key_of(asked)?;
        let text = self.text_arg(asked, set)?.map(str::to_owned);
        if cx.person().id != self.owner.id {
            return Err(refuse("forbidden", 403, "no-right"));
        }
        let (who, scope) = (cx.clone(), self.scope.clone());
        self.off(cx, move |settings| {
            Self::save(settings, &who, &scope, &key, text.as_deref(), set)
        })
        .await
    }

    async fn revert(
        &self,
        _cleared: ClearedRevert<'_>,
        _step: StepRef,
        _at: Utc,
    ) -> Result<Applied, Refusal> {
        Err(refuse(
            "unsupported",
            501,
            "level 1: no log to take a change back from",
        ))
    }

    /// No log, so no change has a name: behind the wrapper every `revert` ends there (`unknown-change` 404).
    async fn command_of(&self, _cx: &Context, _change: &str) -> Result<Option<String>, Refusal> {
        Ok(None)
    }
}
