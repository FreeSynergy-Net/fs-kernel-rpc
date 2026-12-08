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
use fs_interfaces::object::{Registry, Router};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::oneshot;
use tokio_util::task::TaskTracker;

use super::composition::{Composition, order};
use super::{Made, Maker, Start};
use crate::hold_call::Call;
use crate::{Caller, FINISH_TIMEOUT, Hold, Stop, Underway};

#[cfg(test)]
mod tests;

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
/// A handle that is dropped ends its module: the stop of its start value is asked, calls and the work in its
/// [`Underway`] are waited for (at most [`FINISH_TIMEOUT`] each), then the module is dropped. A program that exits without
/// dropping the handles waits for nothing.
///
/// # Errors
/// `InvalidInput`: the needs cannot be met, or two needed modules claim one kind. `NotFound`: the owner source told no owner. Or what a maker said, or the thread
/// did not start. Then nothing keeps running.
pub fn hold_linked(
    composition: Composition,
    makers: Arc<Registry<dyn Maker>>,
) -> io::Result<BTreeMap<String, Hold>> {
    let mut handles = Vec::new();
    let mut wires = BTreeMap::new();
    // Refused here, before a thread or a module exists.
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
        .spawn(move || run(&composition, &makers, wires, &ready))?;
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
                served.spawn_local(serve(module, wire, composition.caller()));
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
    let mut owner = None;
    for maker in order(makers, &composition.owner_from)? {
        let key = maker.key().to_owned();
        let (stop, underway) = (Stop::new(), Underway::new());
        let actor = composition.actor_of(&key);
        let mut start = Start::new((composition.places)(&key), move |c: &Caller| actor.actor(c))
            .with_ending(stop.clone(), underway.clone());
        if let Some(now) = composition.now.clone() {
            start = start.with_clock(Rc::new(move || now()));
        }
        if let Some(owner) = &owner {
            start = start.with_owner(Clone::clone(owner));
        }
        if let Some(me) = composition.own.clone() {
            start = start.with_self_caller(me);
        }
        let owners = owners_of(&key, maker.needs(), living, &composition.caller())?;
        start = start.with_owners(owners);
        let module = maker.make(start).await?;
        // Read from the ONE module the root named; what any other module says is never asked.
        let told = (key == composition.owner_from).then(|| module.me());
        living.push(Living {
            key,
            module,
            stop,
            underway,
        });
        if let Some(told) = told {
            owner = Some(told.ok_or_else(|| {
                io::Error::new(io::ErrorKind::NotFound, "the owner source told no owner")
            })?);
        }
    }
    Ok(())
}

/// Where the door of the module `key` redeems: one redeem-only link per needed module, stamped with `key`.
///
/// # Errors
/// `InvalidInput`: two needed modules claim one kind (or one provider key): nobody is asked then, the start is refused.
fn owners_of(key: &str, needs: &[&str], living: &[Living], caller: &Caller) -> io::Result<Router> {
    let mut owners = Router::new();
    for need in needs {
        let door = living
            .iter()
            .find(|l| l.key == *need)
            .and_then(|l| l.module.redeemable());
        if let Some(door) = door {
            let link = Box::new(door.redeemer_for(key, caller));
            owners.add(link).map_err(|no| {
                let why = format!("the owners of {key}: {} {}", no.kind, no.detail);
                io::Error::new(io::ErrorKind::InvalidInput, why)
            })?;
        }
    }
    Ok(owners)
}

async fn finish(key: &str, underway: &Underway) {
    if let Err(e) = underway.finish(FINISH_TIMEOUT).await {
        eprintln!("fs-rpc linked: {key}: {e}");
    }
}

/// One module: its ONE connection, its jobs, its end.
async fn serve(living: Living, wire: Wire, caller: Caller) {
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
    let client: Client = module.bootstrap(&caller);
    let jobs = TaskTracker::new();
    loop {
        tokio::select! {
            _ = &mut dropped => break,
            () = stop.requested() => break,
            call = calls.recv() => match call {
                Some(call) => { jobs.spawn_local(call(Some(client.clone()))); }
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
