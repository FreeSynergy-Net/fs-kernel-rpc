//! The senders of the door tests: who is on a connection, what each may do, and a service served to one of them.
//!
//! Pattern: Table-driven test data + Decorator (a `PerConnection` that makes the seat the sender stands for).

use std::sync::Arc;

use fs_kernel_way::{Caller};
use fs_rpc::{PerConnection};
use fs_settings::{Actor, InstanceStore, SettingsStore};
use fs_settings_rpc::{SettingsCallers, SettingsService};

use crate::support::{Listed, Server, serve_per, started};

const OTHER: &str = "4242";
const BOT: &str = "77";

/// Who is on the connection, as the transport and whoever makes the connection would say.
#[derive(Clone, Copy)]
pub struct Sender {
    pub name: &'static str,
    /// The caller id the transport names; `None` = the real one (the service's own user).
    id: Option<&'static str>,
    /// The seat is made for a run whose profile lists these commands.
    run: Option<&'static [&'static str]>,
    pub writes: bool,
    pub reads: bool,
    pub watches: bool,
    /// Whether a `human_only` key exists for it; `None`: not held here (reads nothing, or: reads of another person are not
    /// filtered yet).
    pub sees_hidden: Option<bool>,
}

pub const SENDERS: [Sender; 6] = [
    Sender {
        name: "owner",
        id: None,
        run: None,
        writes: true,
        reads: true,
        watches: true,
        sees_hidden: Some(true),
    },
    Sender {
        name: "other person",
        id: Some(OTHER),
        run: None,
        writes: false,
        reads: true,
        watches: true,
        sees_hidden: None,
    },
    Sender {
        name: "bot",
        id: Some(BOT),
        run: None,
        writes: false,
        reads: false,
        watches: false,
        sees_hidden: None,
    },
    Sender {
        name: "run that lists the read",
        id: None,
        run: Some(&["form.read"]),
        writes: false,
        reads: true,
        watches: false,
        sees_hidden: Some(false),
    },
    Sender {
        name: "run that lists the watch",
        id: None,
        run: Some(&["change.watch"]),
        writes: false,
        reads: false,
        watches: false,
        sees_hidden: None,
    },
    Sender {
        name: "run that lists neither",
        id: None,
        run: Some(&["value.set"]),
        writes: false,
        reads: false,
        watches: false,
        sees_hidden: None,
    },
];

struct Seated<S: ?Sized, I: ?Sized> {
    inner: SettingsCallers<S, I>,
    sender: Sender,
}

impl<S, I> PerConnection for Seated<S, I>
where
    S: SettingsStore + ?Sized + 'static,
    I: InstanceStore + ?Sized + 'static,
{
    fn bootstrap(&mut self, real: &Caller) -> capnp::capability::Client {
        let caller = self
            .sender
            .id
            .map_or_else(|| real.clone(), |id| Caller::made_up(id, None));
        if self.sender.run.is_some() {
            return self.inner.connect_run(&caller, &started(real));
        }
        self.inner.bootstrap(&caller)
    }
}

/// `make()` served to `sender`; `BOT` is the one caller that is not a person.
pub fn serve_sender<S, I>(
    socket: &std::path::Path,
    sender: Sender,
    make: impl FnOnce() -> SettingsService<S, I> + Send + 'static,
) -> Server
where
    S: SettingsStore + ?Sized + 'static,
    I: InstanceStore + ?Sized + 'static,
{
    serve_per(socket, move || {
        let mut svc = make();
        svc.actors = Arc::new(|c: &Caller| {
            if c.id() == BOT {
                Actor::Bot
            } else {
                Actor::Person
            }
        });
        let lists = sender.run.unwrap_or_default();
        Seated {
            inner: svc.callers_with(|p| p.with_permits(Listed(lists))),
            sender,
        }
    })
}
