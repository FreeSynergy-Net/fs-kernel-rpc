//! The connection of a socket link: dialled at the first ask, dialled again after it was lost.
//!
//! Pattern: Lazy Initialization of a Proxy's subject, with a time limit around the whole ask. Deviation: none. No retry
//! loop, no remembered failure, no neighbour is started.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use capnp::ErrorKind;
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::Refusal;

use super::decode;
use crate::{Connection, connect};

type Held = Rc<Connection<form_source::Client>>;

/// The neighbour cannot be reached (not running, too slow, or gone while asked).
fn unreachable(why: &str) -> Refusal {
    Refusal::from_wire("unavailable", 503, why, None)
}

/// Pattern: Lazy Proxy subject - the one held connection of a link.
pub(super) struct Dial {
    socket: Option<PathBuf>,
    limit: Duration,
    held: RefCell<Option<Held>>,
    line: String,
    told: Cell<bool>,
    report: Rc<dyn Fn(&str)>,
}

impl Dial {
    pub(super) fn new(
        socket: Option<PathBuf>,
        limit: Duration,
        line: String,
        report: Rc<dyn Fn(&str)>,
    ) -> Self {
        Self {
            socket,
            limit,
            held: RefCell::default(),
            line,
            told: Cell::new(false),
            report,
        }
    }

    async fn dialled(&self) -> Result<Held, Refusal> {
        if !self.told.replace(true) {
            (self.report)(&self.line);
        }
        let socket = self
            .socket
            .as_ref()
            .ok_or_else(|| unreachable("neighbour-has-no-socket"))?;
        // `connect` refuses a server of another user, on every system.
        let connection = connect::<form_source::Client>(socket)
            .await
            .map_err(|_| unreachable("neighbour-not-running"))?;
        let held = Rc::new(connection);
        *self.held.borrow_mut() = Some(held.clone());
        Ok(held)
    }

    /// Ask `call` on the connection, within the limit. A held connection found lost is replaced ONCE, in this ask (a read
    /// may be repeated); a fresh one that fails is the answer.
    pub(super) async fn ask<T>(
        &self,
        call: impl AsyncFn(form_source::Client) -> capnp::Result<T>,
    ) -> Result<T, Refusal> {
        let asked = async {
            let held = self.held.borrow().clone();
            if let Some(held) = held {
                match call(held.client.clone()).await {
                    Err(e) if e.kind == ErrorKind::Disconnected => self.forget(),
                    answered => return answered.map_err(|e| decode::refusal(&e)),
                }
            }
            let fresh = self.dialled().await?;
            call(fresh.client.clone()).await.map_err(|e| {
                if e.kind == ErrorKind::Disconnected {
                    self.forget();
                }
                decode::refusal(&e)
            })
        };
        tokio::time::timeout(self.limit, asked)
            .await
            .unwrap_or_else(|_| {
                self.forget();
                Err(unreachable("neighbour-not-answering"))
            })
    }

    fn forget(&self) {
        self.held.borrow_mut().take();
    }
}
