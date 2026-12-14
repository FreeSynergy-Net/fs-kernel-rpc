//! The start of a module service that WAITS for its owner while it serves.
//!
//! Pattern: Template Method over [`fs_rpc::run_until_signal_serving`] (as [`serve`](crate::serve)) with State (waiting ->
//! ready) from [`fs_rpc::NotSetUpYet`]. Extends: `serve`'s words, sample and exit codes (one private function each, no copy).
//!
//! The person module itself NEVER serves late: it MAKES "me" (its anchor), so it has no owner to wait for. It keeps `serve`.

use std::cell::{Cell, RefCell};
use std::io::Write;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;

use fs_interfaces::owner::LocalOwner;
use fs_rpc::{NotSetUpYet, Serving, run_until_signal_serving};

use crate::owner_watch::{Log, Opened, OwnerWatch};
use crate::serve::{ended, plan};
use crate::{AskEvery, DataDir, DoorStart, Words};

/// Serve the module of `start` and WAIT for its owner while serving: until the owner source answers, every connection gets the
/// empty door ([`fs_rpc::NotSetUpYet`]): pages empty with the notice `not-set-up-yet`, every other call refused `not-set-up-yet`
/// 503 (or `unavailable` 503 for any other owner problem). When "me" comes, the module's own doors are opened and every new
/// connection gets them, without a restart; a connection made before is told "connect again". The source is asked only on a
/// thread of its own, never on the serving thread, at the times of `data/owner_watch.toml`.
///
/// `--sample` never asks the source (as [`serve`](crate::serve)). The exit codes are those of `serve`, but "no owner" is never
/// one: the service stays up. A store that fails to open after "me" ends it with 1, as `serve` does. A found "me" is kept for
/// the life of the process; when the source later answers something else, ONE line `owner-changed ... restart` is written and
/// the asking stops.
///
/// Not for the person module, which makes "me" itself (it keeps [`serve`](crate::serve)).
pub fn serve_late<S: DoorStart + 'static>(
    start: S,
    args: Words,
    owner: impl LocalOwner + 'static,
    err: impl Write + 'static,
) -> ExitCode {
    let serving = Serving::new(start.identity()).with_heartbeat();
    let every = match AskEvery::shipped() {
        Ok(every) => every,
        Err(problem) => {
            let name = start.identity().program;
            let mut err = err;
            let _ = writeln!(err, "{name}: {problem}");
            return ExitCode::FAILURE;
        }
    };
    let log: Log = Rc::new(RefCell::new(Box::new(err)));
    serve_late_with(start, args, Arc::new(owner), &log, serving, every)
}

/// [`serve_late`] with the serving and the ask times in hand (the kit uses tiny windows and keeps a clone of the stop).
pub(crate) fn serve_late_with<S: DoorStart + 'static>(
    start: S,
    args: Words,
    owner: Arc<dyn LocalOwner>,
    log: &Log,
    serving: Serving,
    every: AskEvery,
) -> ExitCode {
    let name = serving.identity.program.clone();
    let planned = plan(&start, args, &mut *log.borrow_mut());
    let (sample, socket, data) = match planned {
        Ok(plan) => plan,
        Err(code) => return code,
    };
    let opened = Rc::new(Cell::new(Opened::Not));
    let served = if sample {
        // A sample is fixed data: the source is never asked.
        run_until_signal_serving(&socket, serving, || async move { start.sample_doors() })
    } else {
        let (ending, report, said) = (serving.clone(), opened.clone(), log.clone());
        run_until_signal_serving(&socket, serving, || async move {
            // A bad folder fails the start at once, before anybody is asked.
            let data = DataDir::prepare(&data)?;
            let late = NotSetUpYet::new(start.provider());
            let watch = OwnerWatch {
                start: Rc::new(start),
                source: owner,
                every,
                late: late.clone(),
                data,
                serving: ending,
                log: said,
                opened: report,
            };
            tokio::task::spawn_local(watch.run());
            Ok(late)
        })
    };
    let code = ended(served, &name, &mut *log.borrow_mut());
    if opened.get() == Opened::Failed {
        return ExitCode::FAILURE;
    }
    code
}
