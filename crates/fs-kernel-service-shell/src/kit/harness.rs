//! One row: the service on this thread, the client of the row on a thread of its own.
//!
//! Pattern: Template Method - start, run the body of the row, stop, join; a failed row stops the service first, so nothing hangs.
//! The service runs HERE so a module's start type needs no `Send`; only the plain facts about it cross to the client.

use std::cell::RefCell;
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use fs_rpc::Serving;
use fs_types::contract_name::CheckedName;

use super::owner::{Opener, ScriptedOwner};
use crate::owner_watch::Log;
use crate::serve_late::serve_late_with;
use crate::{AskEvery, DoorStart, Words};

/// Pattern: Value Object - what the service wrote on its error stream, readable from any thread.
#[derive(Clone, Default)]
pub(super) struct Lines(Arc<Mutex<String>>);

impl Lines {
    pub(super) fn text(&self) -> String {
        self.0.lock().expect("the log").clone()
    }

    /// How many lines mention `word`.
    pub(super) fn with(&self, word: &str) -> usize {
        self.text().lines().filter(|l| l.contains(word)).count()
    }
}

impl Write for Lines {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .expect("the log")
            .push_str(&String::from_utf8_lossy(bytes));
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// What the module says about itself and what the row needs: all plain data, so it can cross to the thread of the row.
pub(super) struct Env {
    pub(super) socket: PathBuf,
    pub(super) data: PathBuf,
    pub(super) lines: Lines,
    pub(super) owner: ScriptedOwner,
    /// Set for a gated source: the row opens it when it wants "me" to come.
    pub(super) gate: Option<Opener>,
    pub(super) every: AskEvery,
    pub(super) provider: String,
    pub(super) commands: Vec<String>,
    pub(super) forms: Vec<String>,
}

/// What the module declares to be called: the `capability` of each entry of `commands`, plus one command nobody declared.
fn commands_of(declaration: &str) -> Vec<String> {
    let mut found: Vec<String> = serde_json::from_str::<serde_json::Value>(declaration)
        .ok()
        .and_then(|d| {
            d.get("commands")?.as_array().map(|list| {
                list.iter()
                    .filter_map(|c| c.get("capability")?.as_str().map(str::to_owned))
                    .collect()
            })
        })
        .unwrap_or_default();
    found.push("kit.undeclared".to_owned());
    found
}

/// The forms of a `forms.json` (`name@version`), plus one nobody declared.
pub(super) fn forms_of(forms: &str) -> Vec<String> {
    let mut found: Vec<String> = serde_json::from_str::<serde_json::Value>(forms)
        .ok()
        .and_then(|d| {
            d.as_array().map(|list| {
                list.iter()
                    .filter_map(|f| {
                        Some(format!(
                            "{}@{}",
                            f.get("name")?.as_str()?,
                            f.get("version")?.as_str()?
                        ))
                    })
                    .collect()
            })
        })
        .unwrap_or_default();
    found.push("kit.undeclared@1.0".to_owned());
    found
}

/// What came of the service after the row.
pub(super) struct Served {
    pub(super) code: ExitCode,
}

/// What one row runs against: its name, the source of the owner, whether the source is gated, the extra words.
pub(super) struct Setup<'a> {
    pub(super) row: &'static str,
    pub(super) owner: ScriptedOwner,
    pub(super) gate: Option<Opener>,
    pub(super) every: AskEvery,
    pub(super) extra: &'a [&'a str],
}

/// Run `body` against the service of `start`, on a temp socket and data folder. A panic of the body is raised here, after the
/// service was stopped.
///
/// # Panics
/// The body panics: the message of the row is raised again.
pub(super) fn run_row<S: DoorStart + Clone + 'static>(
    start: &S,
    forms: &[String],
    setup: Setup<'_>,
    body: impl FnOnce(&Env) + Send + 'static,
) -> Served {
    let Setup {
        row,
        owner,
        gate,
        every,
        extra,
    } = setup;
    let dir = tempfile::tempdir().expect("a temp folder");
    let (socket, data) = (dir.path().join("s"), dir.path().join("data"));
    let lines = Lines::default();
    let env = Env {
        socket: socket.clone(),
        data: data.clone(),
        lines: lines.clone(),
        owner: owner.clone(),
        gate,
        every,
        provider: start.provider().as_str().to_owned(),
        commands: commands_of(start.declaration().0),
        forms: forms.to_vec(),
    };
    let serving = Serving::new(start.identity()).with_heartbeat();
    let stop = serving.stop.clone();
    let client = std::thread::spawn(move || {
        let outcome = catch_unwind(AssertUnwindSafe(|| body(&env)));
        stop.request();
        outcome
    });
    let words: Words = [
        "--socket".into(),
        socket.into_os_string(),
        "--data".into(),
        data.into_os_string(),
    ]
    .into_iter()
    .chain(extra.iter().map(|w| (*w).into()))
    .collect();
    let log: Log = Rc::new(RefCell::new(Box::new(lines)));
    let code = serve_late_with(start.clone(), words, Arc::new(owner), &log, serving, every);
    match client.join() {
        Ok(Ok(())) => Served { code },
        Ok(Err(why)) | Err(why) => {
            eprintln!("kit row {row} failed");
            resume_unwind(why)
        }
    }
}
