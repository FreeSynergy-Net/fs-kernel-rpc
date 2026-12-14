//! Asking the owner source OFF the serving thread and telling the door.
//!
//! Pattern: Polling Consumer (one ask in flight, on a thread of its own; the serving `LocalSet` only awaits a channel).
//! Extends: nothing; drives [`fs_rpc::NotSetUpYet`].
//!
//! A detached thread, so a source that takes 90 s never delays the shutdown (`spawn_blocking` would be waited for when the
//! runtime is dropped). Asks follow one another, so there is exactly one in flight and at most one per window. A source that
//! panics is read as `Unreachable` and asked again in the next window.

use std::cell::{Cell, RefCell};
use std::io::Write;
use std::rc::Rc;
use std::sync::Arc;

use fs_interfaces::owner::{LocalOwner, OwnerProblem};
use fs_rpc::{NotSetUpYet, OsUserIsPerson, Serving, Start};
use fs_types::PersonRef;
use tokio::sync::oneshot;

use crate::kept_me::KeptMe;
use crate::{AskEvery, DataDir, DoorStart};

/// Where the one-line messages go; shared with the caller, which reads the verdict after the serving.
pub(crate) type Log = Rc<RefCell<Box<dyn Write>>>;

/// Whether the opening of the module failed after "me" came (the service then ends with exit code 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Opened {
    Not,
    Failed,
}

/// Pattern: Polling Consumer - what the watch task needs, all of it owned by the task.
pub(crate) struct OwnerWatch<S: DoorStart> {
    pub(crate) start: Rc<S>,
    pub(crate) source: Arc<dyn LocalOwner>,
    pub(crate) every: AskEvery,
    pub(crate) late: NotSetUpYet<S::Doors>,
    pub(crate) data: DataDir,
    pub(crate) serving: Serving,
    pub(crate) log: Log,
    pub(crate) opened: Rc<Cell<Opened>>,
}

/// Ask `source` on a thread of its own and wait for the answer without blocking the thread of the caller.
pub(crate) async fn ask(source: &Arc<dyn LocalOwner>) -> Result<PersonRef, OwnerProblem> {
    let failed = |reason: &str| OwnerProblem::Unreachable {
        reason: reason.to_owned(),
    };
    let (send, answer) = oneshot::channel();
    let source = Arc::clone(source);
    let thread = std::thread::Builder::new()
        .name("owner-ask".into())
        .spawn(move || {
            // A source that panics drops `send`: the receiver sees it as "no answer".
            let _ = send.send(source.owner());
        });
    if thread.is_err() {
        return Err(failed("the owner source could not be asked (no thread)"));
    }
    answer
        .await
        .unwrap_or_else(|_| Err(failed("the owner source failed")))
}

impl<S: DoorStart + 'static> OwnerWatch<S> {
    fn say(&self, line: &dyn std::fmt::Display) {
        let _ = writeln!(self.log.borrow_mut(), "{line}");
    }

    /// Ask until "me" is there, open the module for it, hand its doors over, then (if the times say so) keep asking to notice
    /// a change of "me". Never ends the process for lack of an owner.
    pub(crate) async fn run(self) {
        let me = loop {
            match ask(&self.source).await {
                Ok(me) => break me,
                Err(problem) => self.late.told(problem),
            }
            tokio::time::sleep(self.every.while_waiting()).await;
        };
        let value = Start::new(self.data.path(), OsUserIsPerson)
            .with_serving(&self.serving)
            .with_owner(me.clone());
        match self.start.doors(&value).await {
            Ok(doors) => self.late.hand_over(doors),
            Err(e) => {
                let program = self.serving.identity.program.clone();
                self.say(&format_args!("{program}: {e}"));
                self.opened.set(Opened::Failed);
                self.serving.stop.request();
                return;
            }
        }
        let Some(window) = self.every.after_found() else {
            return;
        };
        let mut kept = KeptMe::new(me);
        loop {
            tokio::time::sleep(window).await;
            if let Some(drift) = kept.heard(&ask(&self.source).await) {
                let program = self.serving.identity.program.clone();
                self.say(&format_args!("{program}: {drift}"));
                return;
            }
        }
    }
}
