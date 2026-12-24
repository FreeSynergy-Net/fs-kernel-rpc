//! Asking the owner source OFF the serving thread and telling the door.
//!
//! Pattern: Polling Consumer (one ask in flight, on a thread of its own; the serving `LocalSet` only awaits a channel).
//! Extends: nothing; it drives `fs_rpc::NotSetUpYet` (waiting -> ready) and, after the hand-over, a [`KeptMe`].
//! A source that panics or fails is read as `Unreachable` and asked again in the next window: the service never ends because of it.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use fs_kernel_interfaces::owner::{LocalOwner, OwnerProblem};
use fs_kernel_types::PersonRef;
use fs_rpc::{NotSetUpYet, Serving, SharedWay};

use crate::kept_me::KeptMe;
use crate::log::Log;
use crate::started::start_value;
use crate::{AskEvery, DoorStart};
use fs_kernel_trusted_path::PrivateDataDir;

/// How the watch ended the service, read after the serving (a two-value object, not a `bool`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ending {
    Clean,
    /// The module could not be opened for the "me" that was found: the exit code is a failure, as in `serve`.
    OpenFailed,
}

/// Everything the watch task works with; built by `serve_late`.
pub(crate) struct OwnerWatch<S: DoorStart> {
    pub(crate) start: Rc<S>,
    pub(crate) source: Arc<dyn LocalOwner>,
    pub(crate) every: AskEvery,
    pub(crate) late: NotSetUpYet<S::Doors>,
    pub(crate) data: PrivateDataDir,
    pub(crate) serving: Serving,
    pub(crate) way: SharedWay,
    pub(crate) log: Log,
    pub(crate) ending: Rc<Cell<Ending>>,
}

/// Ask `source` once, on a thread that is not the serving one. A detached thread: a slow ask never delays the shutdown (the
/// runtime does not wait for it). A thread that cannot start, or a source that panics, is `Unreachable`.
async fn ask_off_thread(source: &Arc<dyn LocalOwner>) -> Result<PersonRef, OwnerProblem> {
    let failed = |reason: &str| OwnerProblem::Unreachable {
        reason: reason.into(),
    };
    let (tell, heard) = tokio::sync::oneshot::channel();
    let source = Arc::clone(source);
    let thread = std::thread::Builder::new()
        .name("owner-ask".into())
        .spawn(move || {
            let _ = tell.send(source.owner());
        });
    if thread.is_err() {
        return Err(failed("the owner source could not be asked"));
    }
    heard
        .await
        .unwrap_or_else(|_| Err(failed("the owner source failed")))
}

impl<S: DoorStart + 'static> OwnerWatch<S> {
    /// Until "me" is found: ask, tell the door what was heard, wait a window. Then open the module and hand over; then, if asked
    /// to, keep watching for a change of "me". Never ends the process on a problem of the source.
    pub(crate) async fn run(self) {
        let me = loop {
            match ask_off_thread(&self.source).await {
                Ok(me) => break me,
                Err(problem) => self.late.told(problem),
            }
            tokio::time::sleep(self.every.while_waiting()).await;
        };
        if self.hand_over(&me).await == HandedOver::Yes {
            self.watch_drift(me).await;
        }
    }

    /// Open the module for `me` exactly as `serve` does and hand its doors over. Failure: one line, the service stops.
    async fn hand_over(&self, me: &PersonRef) -> HandedOver {
        let opened = match start_value(
            self.start.as_ref(),
            &self.data,
            &self.serving,
            Some(me.clone()),
            &self.way,
        ) {
            Ok(value) => self.start.doors(&value).await,
            Err(e) => Err(e),
        };
        match opened {
            Ok(doors) => {
                self.late.hand_over(doors);
                HandedOver::Yes
            }
            Err(e) => {
                self.log.line(&self.start.identity().program, e);
                self.ending.set(Ending::OpenFailed);
                self.serving.stop.request();
                HandedOver::No
            }
        }
    }

    /// After the hand-over: ask again every `after_found` and say ONCE when the source answers another "me" or none.
    async fn watch_drift(&self, me: PersonRef) {
        let Some(window) = self.every.after_found() else {
            return;
        };
        let mut kept = KeptMe::new(me);
        while !kept.has_drifted() {
            tokio::time::sleep(window).await;
            let answer = ask_off_thread(&self.source).await;
            if let Some(drift) = kept.heard(&answer) {
                self.log.line(&self.start.identity().program, drift);
            }
        }
    }
}

/// Whether the doors were handed over.
#[derive(Clone, Copy, PartialEq, Eq)]
enum HandedOver {
    Yes,
    No,
}
