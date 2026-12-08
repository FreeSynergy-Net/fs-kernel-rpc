//! The one start of a module service.
//!
//! Pattern: Template Method over [`fs_rpc::run_until_signal_serving`] with the hooks of [`ServiceStart`]. The order: words,
//! owner (never in a sample), signals, socket, heartbeat, data folder, store, serving.
//! Extends: `fs_rpc::run_until_signal_serving`

use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use fs_interfaces::owner::LocalOwner;
use fs_rpc::handled::Handled;
use fs_rpc::{OwnerService, Serving, run_until_signal_serving};
use fs_types::PersonRef;

use crate::words::Asked;
use crate::{DataDir, ServiceStart, Words};

/// Serve the module of `start` as the words ask. `owner` is asked ONCE and only without `--sample`; a source that has to
/// wait for the person does that itself. Without an owner nothing is bound and nothing is opened: no owner is made up.
///
/// The exit code: 0 after a signal, `Control.stop` or `--help`; 2 for a mistake in the words; 1 when there is no owner or
/// the serving failed. What went wrong is one line on `err`.
pub fn serve<S: ServiceStart>(
    start: &S,
    args: Words,
    owner: &dyn LocalOwner,
    err: &mut dyn Write,
) -> ExitCode {
    let identity = start.identity();
    let name = identity.program.clone();
    let (sample, socket, data) = match args.asked(start.module()) {
        Ok(Asked::Serve {
            sample,
            socket,
            data,
        }) => (sample, socket, data),
        Ok(Asked::Help) => {
            println!(
                "{name} [serve] [--socket PATH] [--data DIR] [--instance DOMAIN] [--sample]\n{}\n--sample serves fixed sample data on its own socket and opens no data folder.",
                start.about().0
            );
            return ExitCode::SUCCESS;
        }
        Err(problem) => {
            let _ = writeln!(err, "{name}: {problem}");
            return ExitCode::from(2);
        }
    };
    let me = if sample {
        None
    } else {
        match owner.owner() {
            Ok(me) => Some(me),
            Err(why) => {
                let _ = writeln!(
                    err,
                    "{name}: person service has no \"me\" yet: start the person module first, it creates the anchor at its first start ({why})"
                );
                return ExitCode::FAILURE;
            }
        }
    };
    let program = name.clone();
    let serving = Serving::new(identity).with_heartbeat();
    let served = run_until_signal_serving(&socket, serving, || async move {
        let (parts, me) = open(start, me, &data).await?;
        let core = Handled::new(parts).map_err(|refused| io::Error::other(refused.detail))?;
        Ok(OwnerService::new(core, me).reporting(move |why| {
            eprintln!("{program}: connection dropped, the system did not say who it is: {why}");
        }))
    });
    match served {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            let _ = writeln!(err, "{name}: {e}");
            if e.kind() == io::ErrorKind::Interrupted {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
    }
}

/// The parts and the person they serve: the store of the owner, or without one the sample.
async fn open<S: ServiceStart>(
    start: &S,
    me: Option<PersonRef>,
    data: &Path,
) -> io::Result<(S::Parts, PersonRef)> {
    let Some(me) = me else {
        return start.sample();
    };
    let data = DataDir::prepare(data)?;
    Ok((start.open(&data, &me).await?, me))
}
