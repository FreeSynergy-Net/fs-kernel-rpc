//! `Admin`: the port `InstanceStore` for ONE actor. The actor is the identity of the CONNECTION (never the `by` a client claims);
//! time and OS user are the service's.
//!
//! Pattern: Adapter (contract -> port `InstanceStore`).

use crate::Coded;
use std::rc::Rc;
use std::sync::Arc;

use fs_rpc::READ_COMMAND;

use fs_settings::{
    Admin, InstanceStore, Layer, Raw, SettingCode, SettingKey, SettingsStore, Value, keys,
    system_clock,
};
use fs_kernel_types::Reference;

use super::port::Held;
use super::{Door, Shared, blocking, err};
use crate::settings_capnp::admin;
use crate::wire::{read_id, read_raw, write_log_entry};

/// The most log entries one answer holds (a client reads on with `after`).
pub const MAX_LOG: u32 = 200;

pub(crate) struct AdminImpl<S: ?Sized, I: ?Sized> {
    shared: Rc<Shared<S, I>>,
    instance: Arc<I>,
    actor: Reference,
    os_user: Option<String>,
    /// The seat of the connection: every key it names goes through the guard, every write asks it first.
    door: Rc<Door>,
}

impl<S: ?Sized, I: ?Sized> AdminImpl<S, I> {
    pub(crate) fn new(
        shared: Rc<Shared<S, I>>,
        instance: Arc<I>,
        who: (Reference, Option<String>),
        door: Rc<Door>,
    ) -> Self {
        Self {
            shared,
            instance,
            actor: who.0,
            os_user: who.1,
            door,
        }
    }

    /// The key a call that writes names: refused like an undeclared one when the seat cannot see it, then `no-right` for every
    /// bot and every run.
    fn key(&self, text: &str) -> Result<SettingKey, capnp::Error> {
        let key = SettingKey::parse(text).map_err(|c| err(&c))?;
        self.shared
            .guard
            .refuse(self.door.view(), &key)
            .map_err(|c| err(&c))?;
        self.door.seat_writes(key.as_str()).map_err(|c| err(&c))?;
        Ok(key)
    }
}

impl<S, I> AdminImpl<S, I>
where
    S: SettingsStore + ?Sized + 'static,
    I: InstanceStore + ?Sized + 'static,
{
    /// The module's own admin handle for this seat: it holds the lock right, the declarations and the reason rule. The actor is
    /// the connection's, the time the service's.
    fn handle(&self) -> Admin {
        Admin {
            store: Arc::new(Held {
                port: self.instance.clone(),
                clock: Some(self.shared.svc.now.clone()),
            }),
            rights: self
                .shared
                .svc
                .rights
                .rights(&self.door.cx, self.door.owner.as_ref()),
            by: self.actor.clone(),
            catalog: self.shared.svc.catalog.clone(),
            clock: system_clock,
        }
    }

    /// Runs one instance write on the blocking pool and tells the watchers when something changed.
    async fn write(
        &self,
        f: impl FnOnce(&Admin) -> Result<bool, Coded<SettingCode>> + Send + 'static,
    ) -> Result<bool, capnp::Error> {
        let (admin, os_user) = (self.handle(), self.os_user.clone());
        let changed = blocking(move || crate::caller::scoped(os_user, || f(&admin)))
            .await?
            .map_err(|c| err(&c))?;
        if changed {
            let port = self.shared.svc.person.clone();
            self.shared
                .listeners
                .tell(blocking(move || port.stamp().0).await?);
        }
        Ok(changed)
    }
}

/// The wire's raw value as a value of the key's declared kind (`Admin` takes values).
fn value(admin: &Admin, key: &SettingKey, raw: &Raw) -> Result<Value, Coded<SettingCode>> {
    let d = admin
        .catalog
        .get(key)
        .ok_or_else(|| Coded::new(SettingCode::NotDeclared).with_text(keys::KEY, key.as_str()))?;
    d.kind.read(key, Layer::Instance, raw)
}

impl<S, I> admin::Server for AdminImpl<S, I>
where
    S: SettingsStore + ?Sized + 'static,
    I: InstanceStore + ?Sized + 'static,
{
    async fn set(
        self: Rc<Self>,
        params: admin::SetParams,
        mut results: admin::SetResults,
    ) -> Result<(), capnp::Error> {
        let p = params.get()?;
        let key = self.key(p.get_key()?.to_str()?)?;
        let raw = read_raw(p.get_value()?).map_err(|c| err(&c))?;
        let changed = self
            .write(move |a| a.set_default(&key, Some(&value(a, &key, &raw)?)))
            .await?;
        results.get().set_changed(changed);
        Ok(())
    }

    async fn clear(
        self: Rc<Self>,
        params: admin::ClearParams,
        mut results: admin::ClearResults,
    ) -> Result<(), capnp::Error> {
        let key = self.key(params.get()?.get_key()?.to_str()?)?;
        let changed = self.write(move |a| a.set_default(&key, None)).await?;
        results.get().set_changed(changed);
        Ok(())
    }

    async fn lock(
        self: Rc<Self>,
        params: admin::LockParams,
        mut results: admin::LockResults,
    ) -> Result<(), capnp::Error> {
        let p = params.get()?;
        let key = self.key(p.get_key()?.to_str()?)?;
        let value = read_raw(p.get_value()?).map_err(|c| err(&c))?;
        let reason = p.get_reason()?.to_str()?.to_owned();
        let changed = self
            .write(move |a| {
                let value = self::value(a, &key, &value)?;
                a.lock(&key, &value, &reason)
            })
            .await?;
        results.get().set_changed(changed);
        Ok(())
    }

    async fn unlock(
        self: Rc<Self>,
        params: admin::UnlockParams,
        mut results: admin::UnlockResults,
    ) -> Result<(), capnp::Error> {
        let p = params.get()?;
        let key = self.key(p.get_key()?.to_str()?)?;
        let reason = p.get_reason()?.to_str()?.to_owned();
        let changed = self.write(move |a| a.unlock(&key, &reason)).await?;
        results.get().set_changed(changed);
        Ok(())
    }

    async fn log(
        self: Rc<Self>,
        params: admin::LogParams,
        mut results: admin::LogResults,
    ) -> Result<(), capnp::Error> {
        self.shared.clears(&self.door, READ_COMMAND).await?;
        let p = params.get()?;
        let after = read_id(p.get_after()?);
        let size = p.get_size().clamp(1, MAX_LOG);
        let (port, guard, kind) = (
            self.instance.clone(),
            self.shared.guard.clone(),
            self.door.view(),
        );
        let page = blocking(move || guard.log(kind, &port, after, size)).await?;
        // The wire has no `cut`: a page that stopped at the read limit with nothing to show is an error, never an empty page that
        // looks like the end of the log (the client turns repeats of it into `history-stuck`).
        if page.lines.is_empty() && page.cut {
            return Err(crate::problem::history_cut());
        }
        let entries = page.lines;
        let mut list = results
            .get()
            .init_entries(u32::try_from(entries.len()).unwrap_or(0));
        for (i, e) in (0..).zip(&entries) {
            write_log_entry(list.reborrow().get(i), e).map_err(|c| err(&c))?;
        }
        Ok(())
    }
}
