//! The one start of a module service.
//!
//! Pattern: Template Method over [`fs_rpc::run_until_signal_serving`] with the hooks of [`DoorStart`]. The order: words,
//! owner (never in a sample), signals, socket, heartbeat, data folder, doors, serving.
//! Extends: `fs_rpc::run_until_signal_serving`

use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use fs_kernel_interfaces::owner::LocalOwner;
use fs_rpc::{OsUserIsPerson, Serving, Start, run_until_signal_serving};

use crate::owner::OwnerNeed;
use crate::words::Asked;
use crate::{DataDir, DoorStart, Words};

/// Serve the module of `start` as the words ask. `owner` is asked ONCE and only without `--sample`; a source that has to
/// wait for the person does that itself. Without an owner nothing is bound and nothing is opened, unless the declaration of the
/// service says the owner is optional (see [`DoorStart`]); no owner is ever made up.
///
/// The exit code: 0 after a signal, `Control.stop` or `--help`; 2 for a mistake in the words; 1 when there is no owner or
/// the serving failed. What went wrong is one line on `err`.
pub fn serve<S: DoorStart>(
    start: &S,
    args: Words,
    owner: &dyn LocalOwner,
    err: &mut dyn Write,
) -> ExitCode {
    let identity = start.identity();
    let name = identity.program.clone();
    let Wanted {
        sample,
        socket,
        data,
    } = match Wanted::of(start, args, err) {
        Ok(wanted) => wanted,
        Err(code) => return code,
    };
    let me = if sample {
        None
    } else {
        match OwnerNeed::declared(start.declaration()).ask(owner) {
            Ok((me, without)) => {
                if let Some(why) = without {
                    let _ = writeln!(
                        err,
                        "{name}: no \"me\" yet, serving without an owner: nothing changes until a start with one ({why})"
                    );
                }
                me
            }
            Err(why) => {
                let _ = writeln!(
                    err,
                    "{name}: person service has no \"me\" yet: start the person module first, it creates the anchor at its first start ({why})"
                );
                return ExitCode::FAILURE;
            }
        }
    };
    let serving = Serving::new(identity).with_heartbeat();
    let ending = serving.clone();
    let served = run_until_signal_serving(&socket, serving, || async move {
        if sample {
            return start.sample_doors();
        }
        let data = DataDir::prepare(&data)?;
        let mut value = Start::new(data.path(), OsUserIsPerson).with_serving(&ending);
        if let Some(me) = me {
            value = value.with_owner(me);
        }
        start.doors(&value).await
    });
    exit_of(served, &name, err)
}

/// Pattern: Value Object - what the words of a start asked for: a sample or the real thing, the socket and the data folder.
pub(crate) struct Wanted {
    pub(crate) sample: bool,
    pub(crate) socket: PathBuf,
    pub(crate) data: PathBuf,
}

impl Wanted {
    /// Read the words. `Err(code)`: nothing is served, this is the exit code (`--help` is 0, a mistake in the words is 2; the
    /// line was written). Written once for [`serve`] and `serve_late`.
    pub(crate) fn of<S: DoorStart>(
        start: &S,
        args: Words,
        err: &mut dyn Write,
    ) -> Result<Self, ExitCode> {
        let name = start.identity().program;
        match args.asked(start.module(), start.default_data()) {
            Ok(Asked::Serve {
                sample,
                socket,
                data,
            }) => Ok(Self {
                sample,
                socket,
                data,
            }),
            Ok(Asked::Help) => {
                println!(
                    "{name} [serve] [--socket PATH] [--data DIR] [--sample]\n{}\n--sample serves fixed sample data on its own socket and opens no data folder.",
                    start.about().0
                );
                Err(ExitCode::SUCCESS)
            }
            Err(problem) => {
                let _ = writeln!(err, "{name}: {problem}");
                Err(ExitCode::from(2))
            }
        }
    }
}

/// The exit code of a serving: 0 after a signal or a stop, 1 when it failed (one line on `err`).
pub(crate) fn exit_of(served: io::Result<()>, name: &str, err: &mut dyn Write) -> ExitCode {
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
