//! The start of a module service that waits for its owner while it serves.
//!
//! Pattern: Template Method over [`fs_rpc::run_until_signal_serving`] (as `serve`) + State (`fs_rpc::NotSetUpYet`: waiting -> ready).
//! Extends: `serve` (the words, the sample and the exit codes are the same code, `Wanted` and `exit_of`).

use std::cell::Cell;
use std::io::Write;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;

use fs_kernel_interfaces::owner::LocalOwner;
use fs_rpc::{NotSetUpYet, Serving, run_until_signal_serving};

use crate::log::Log;
use crate::owner_watch::{Ending, OwnerWatch};
use crate::serve::{Wanted, exit_of};
use crate::{AskEvery, DoorStart, Words};
use fs_kernel_trusted_path::PrivateDataDir;

/// Serve the module of `start` and WAIT for its owner while serving: until the owner source answers, every connection gets the
/// empty door (`fs_rpc::NotSetUpYet`): pages empty with the notice `not-set-up-yet`, every other call refused `not-set-up-yet`
/// 503 (or `unavailable` 503 for any other owner problem, fail closed). When "me" comes, the module's own doors are opened
/// and every NEW connection gets them, without a restart; a connection made before is told to connect again. The source is
/// asked only on a thread of its own, never on the serving thread, at the pace of [`AskEvery::shipped`].
///
/// `--sample` never asks the source (as `serve`). Exit codes as `serve`, but "no owner" is never one: the service stays up. The
/// declaration of the service (`owner: optional`) is not read here and never picks the start mode (A1, 24.12.2026: signed module
/// data must not switch off the wait): a module that needs no owner passes a source that answers at once.
pub fn serve_late<S: DoorStart + 'static>(
    start: S,
    args: Words,
    owner: impl LocalOwner + 'static,
    err: impl Write + 'static,
) -> ExitCode {
    let mut err = err;
    let every = match AskEvery::shipped() {
        Ok(every) => every,
        Err(why) => {
            let _ = writeln!(err, "{}: {why}", start.identity().program);
            return ExitCode::FAILURE;
        }
    };
    let serving = Serving::new(start.identity()).with_heartbeat();
    serve_late_with(start, args, owner, err, serving, every)
}

/// [`serve_late`] with the `serving` (its stop can be asked by the caller) and the asking times of the caller.
pub(crate) fn serve_late_with<S: DoorStart + 'static>(
    start: S,
    args: Words,
    owner: impl LocalOwner + 'static,
    err: impl Write + 'static,
    serving: Serving,
    every: AskEvery,
) -> ExitCode {
    let log = Log::new(err);
    let name = start.identity().program;
    let Wanted {
        sample,
        socket,
        data,
        way,
    } = match Wanted::of(&start, args, &mut log.clone()) {
        Ok(wanted) => wanted,
        Err(code) => return code,
    };
    let ending = Rc::new(Cell::new(Ending::Clean));
    let source: Arc<dyn LocalOwner> = Arc::new(owner);
    let (watch_log, watch_ending, watch_serving) = (log.clone(), ending.clone(), serving.clone());
    let served = run_until_signal_serving(&socket, serving, || async move {
        let late = NotSetUpYet::new(start.provider());
        if sample {
            // The sample never asks the source: the sample doors are handed over at once.
            late.hand_over(start.sample_doors()?);
            return Ok(late);
        }
        // The folder is checked BEFORE "me": a bad folder still fails the start at once.
        let data = PrivateDataDir::prepare(&data, &fs_rpc::host_folder_check())?;
        tokio::task::spawn_local(
            OwnerWatch {
                start: Rc::new(start),
                source,
                every,
                late: late.clone(),
                data,
                serving: watch_serving,
                way,
                log: watch_log,
                ending: watch_ending,
            }
            .run(),
        );
        Ok(late)
    });
    let code = exit_of(served, &name, &mut log.clone());
    if ending.get() == Ending::OpenFailed {
        return ExitCode::FAILURE;
    }
    code
}
