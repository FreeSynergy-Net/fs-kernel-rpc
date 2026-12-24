//! Several modules on ONE module thread, wired, each with its own [`Hold`].
//!
//! Pattern: Composition Root step + Adapter (every module stands behind the same handle as a socket connection) + RAII (the
//! handle is the module: dropping it asks the module's stop, waits for its writes and drops it). One thread, because the
//! links between modules are `Rc`; a slow module holds the others up (card LS-C3). Deviation from `hold_in_process`: the
//! thread ends with the LAST handle, not with any one.
//!
//! SECURITY: every seat is made here, once per connection, from the caller word of this crate; a job gets the capability of
//! the one connection of its module and cannot make another one.

use std::collections::BTreeMap;
use std::io;
use std::rc::Rc;
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

use capnp::capability::Client;
use fs_kernel_interfaces::object::Registry;
use fs_kernel_interfaces::vault::NoVaultAccess;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::oneshot;
use tokio_util::task::TaskTracker;

use super::composition::{Composition, order};
use super::{Made, Maker, Start};
use crate::hold_call::Call;
use crate::{Attested, FINISH_TIMEOUT, Hold, Stop, Underway};
use fs_kernel_way::Caller;
use links::{neighbours_of, owners_of};
use owner::Owner;

mod links;
mod owner;
#[cfg(test)]
mod owner_tests;
#[cfg(test)]
mod reader_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod window_tests;

const CLOSE_GRACE: Duration = Duration::from_millis(100);

/// What the thread of the handle keeps of one module.
struct Wire {
    calls: UnboundedReceiver<Call>,
    dropped: oneshot::Receiver<()>,
    ended: oneshot::Sender<()>,
}

/// What the handle keeps of one module.
struct Handle {
    key: String,
    calls: UnboundedSender<Call>,
    stop: oneshot::Sender<()>,
    ended: oneshot::Receiver<()>,
}

/// One module that was made, before it serves.
struct Living {
    key: String,
    module: Box<dyn Made>,
    stop: Stop,
    underway: Underway,
}

/// Pattern: RAII - the module thread, shared by the handles; the last one joins it.
struct ModuleThread(Option<JoinHandle<()>>);

impl Drop for ModuleThread {
    fn drop(&mut self) {
        if let Some(thread) = self.0.take() {
            // A poisoned handle cannot happen: only the last owner is here.
            let _ = thread.join();
        }
    }
}

/// Makes every module of `makers` on one new thread, in the order of their needs (the owner source of `composition` first),
/// hands each its [`Start`], and answers one [`Hold`] per provider id. [`Hold::call`] jobs get the module's capability.
/// Blocks until all are made.
///
/// The owner source may tell NO owner (an empty store: the form for "me" is not reached yet). The start goes on: a module that
/// needs the owner ([`OwnerNeed::Needs`], the default) is not made and its door refuses `owner-no-me` (`not-set-up-yet` 503);
/// a module that does not is made as usual. Nothing is derived from an absent owner (see `owner.rs`).
///
/// A handle that is dropped ends its module: the stop of its start value is asked, calls and the work in its
/// [`Underway`] are waited for (at most [`FINISH_TIMEOUT`] each), then the module is dropped. A program that exits without
/// dropping the handles waits for nothing.
///
/// # Errors
/// `InvalidInput`: the needs cannot be met, or two needed modules claim one kind. Or what a maker said, or the thread
/// did not start. Then nothing keeps running.
pub fn hold_linked(
    composition: Composition,
    makers: Arc<Registry<dyn Maker>>,
) -> io::Result<BTreeMap<String, Hold>> {
    let mut handles = Vec::new();
    let mut wires = BTreeMap::new();
    // Refused here, before a thread or a module exists.
    let window = composition.window_stamp()?;
    for maker in order(&makers, &composition.owner_from)? {
        let (calls, received) = unbounded_channel::<Call>();
        let (stop, dropped) = oneshot::channel();
        let (ended, end) = oneshot::channel();
        let wire = Wire {
            calls: received,
            dropped,
            ended,
        };
        wires.insert(maker.key().to_owned(), wire);
        handles.push(Handle {
            key: maker.key().to_owned(),
            calls,
            stop,
            ended: end,
        });
    }
    let (ready, answer) = mpsc::channel::<io::Result<()>>();
    let thread = std::thread::Builder::new()
        .name("fs-hold-linked".to_owned())
        .spawn(move || run(&composition, &makers, wires, window.as_ref(), &ready))?;
    let thread = ModuleThread(Some(thread));
    answer
        .recv()
        .map_err(|_| io::Error::other("the module thread ended"))??;
    let thread = Arc::new(thread);
    Ok(handles
        .into_iter()
        .map(|handle| {
            let (shared, ended) = (thread.clone(), handle.ended);
            let hold = Hold {
                stop: Some(handle.stop),
                end: Some(Box::new(move || {
                    // An error says the task is gone, which is the end as well.
                    let _ = futures::executor::block_on(ended);
                    drop(shared);
                })),
                calls: Some(handle.calls),
            };
            (handle.key, hold)
        })
        .collect())
}

fn run(
    composition: &Composition,
    makers: &Registry<dyn Maker>,
    mut wires: BTreeMap<String, Wire>,
    window: Option<&Attested>,
    ready: &mpsc::Sender<io::Result<()>>,
) {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(e) => return drop(ready.send(Err(e))),
    };
    let local = tokio::task::LocalSet::new();
    local.block_on(&runtime, async {
        let living = match make_all(composition, makers).await {
            Ok(living) => living,
            Err(e) => return drop(ready.send(Err(e))),
        };
        let served = TaskTracker::new();
        for module in living {
            if let Some(wire) = wires.remove(&module.key) {
                // Checked once in `hold_linked`; the window alone gets the stamp.
                served.spawn_local(serve(module, wire, composition.caller(), window.cloned()));
            }
        }
        let _ = ready.send(Ok(()));
        served.close();
        served.wait().await;
    });
    runtime.block_on(async {
        let _ = tokio::time::timeout(CLOSE_GRACE, local).await;
    });
}

/// All modules, or none: after a failure the writes of those already made are waited for.
async fn make_all(
    composition: &Composition,
    makers: &Registry<dyn Maker>,
) -> io::Result<Vec<Living>> {
    let mut living: Vec<Living> = Vec::new();
    let made = make_each(composition, makers, &mut living).await;
    if let Err(e) = made {
        for module in living.iter().rev() {
            module.stop.request();
            finish(&module.key, &module.underway).await;
        }
        return Err(e);
    }
    Ok(living)
}

async fn make_each(
    composition: &Composition,
    makers: &Registry<dyn Maker>,
    living: &mut Vec<Living>,
) -> io::Result<()> {
    let mut owner = Owner::default();
    for maker in order(makers, &composition.owner_from)? {
        let key = maker.key().to_owned();
        let (stop, underway) = (Stop::new(), Underway::new());
        let actor = composition.actor_of(&key);
        let data = fs_kernel_trusted_path::PrivateDataDir::prepare(
            &(composition.places)(&key),
            &crate::host_folder_check(),
        )?;
        let mut start = Start::new(data, move |c: &Caller| actor.actor(c))
            .with_ending(stop.clone(), underway.clone());
        if let Some(now) = composition.now.clone() {
            start = start.with_clock(now);
        }
        start = owner.handed_to(start);
        if let Some(me) = composition.own.clone() {
            start = start.with_self_caller(me);
        }
        let owners = owners_of(&key, maker.needs(), living, &composition.caller())?;
        start = start.with_owners(owners);
        let caller = composition.caller();
        let neighbours = neighbours_of(&key, maker.needs(), maker.reads(), living, &caller)?;
        start = start.with_neighbours(neighbours);
        // No composition choice names a vault door yet (V6): every module of a linked root holds the Null Object, never a real door.
        start = start.with_vault_door(Rc::new(NoVaultAccess));
        // Told to the owner state: it decides alone whether this module may be made (Tell, don't ask).
        let module = match owner.stand_in_for(maker, &key)? {
            Some(refusing) => refusing,
            None => maker.make(start).await?,
        };
        // Read from the ONE module the root named; what any other module says is never asked.
        let told = (key == composition.owner_from).then(|| module.me());
        living.push(Living {
            key,
            module,
            stop,
            underway,
        });
        if let Some(told) = told {
            owner = Owner::heard(told);
        }
    }
    Ok(())
}

async fn finish(key: &str, underway: &Underway) {
    if let Err(e) = underway.finish(FINISH_TIMEOUT).await {
        eprintln!("fs-rpc linked: {key}: {e}");
    }
}

/// One module: its ONE connection, its jobs, its end.
async fn serve(living: Living, wire: Wire, caller: Caller, window: Option<Attested>) {
    let Living {
        key,
        mut module,
        stop,
        underway,
    } = living;
    let Wire {
        mut calls,
        mut dropped,
        ended,
    } = wire;
    // A window the door does not serve (`Made::window` says `None`) is no connection: every call answers `NotConnected`.
    let client: Option<Client> = match window {
        Some(attested) => module.window(&caller, attested),
        None => Some(module.bootstrap(&caller)),
    };
    let jobs = TaskTracker::new();
    loop {
        tokio::select! {
            _ = &mut dropped => break,
            () = stop.requested() => break,
            call = calls.recv() => match call {
                Some(call) => { jobs.spawn_local(call(client.clone())); }
                None => break,
            },
        }
    }
    // From here on a call answers "the hold ended".
    drop(calls);
    stop.request();
    jobs.close();
    if tokio::time::timeout(FINISH_TIMEOUT, jobs.wait())
        .await
        .is_err()
    {
        eprintln!("fs-rpc linked: {key}: calls did not finish within {FINISH_TIMEOUT:?}");
    }
    finish(&key, &underway).await;
    drop(client);
    drop(module);
    let _ = ended.send(());
}
