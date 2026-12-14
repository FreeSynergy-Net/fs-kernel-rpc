//! The calls of the rows: what a client of the waiting service sees.
//!
//! Pattern: Test double helpers - one small call per method of `FormSource`, each answered as a [`Got`].

use std::future::Future;
use std::path::Path;
use std::time::{Duration, Instant};

use fs_interfaces::formsource_capnp::form_source;
use fs_rpc::{Connection, Problem, connect};

/// How long a row waits for something that must happen (a socket, an ask, a hand-over). A test limit, not a policy.
pub(super) const PATIENCE: Duration = Duration::from_secs(10);

/// What a page said.
#[derive(Debug)]
pub(super) struct Seen {
    pub(super) records: usize,
    pub(super) next_empty: bool,
    pub(super) has_total: bool,
    /// The kind word and the text name of the notice, if the page has one.
    pub(super) notice: Option<(String, String)>,
}

/// A refusal as its problem: the type (`form-source-not-set-up-yet`), the status and the code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Refused {
    pub(super) kind: String,
    pub(super) status: u16,
    pub(super) detail: String,
}

/// What a call came to.
#[derive(Debug)]
pub(super) enum Got {
    Page(Seen),
    /// The call was accepted: no refusal (it must not happen before "me").
    Done,
    Refused(Refused),
    /// No problem came, the call itself failed (a lost connection).
    Lost(capnp::Error),
}

impl Got {
    /// Refused with this problem type and status.
    pub(super) fn refused_as(&self, kind: &str, status: u16) -> bool {
        matches!(self, Self::Refused(r) if r.kind == format!("form-source-{kind}") && r.status == status)
    }

    /// An empty page that says `kind`.
    pub(super) fn noticed(&self, kind: &str) -> bool {
        matches!(self, Self::Page(s) if s.notice.as_ref().is_some_and(|(k, _)| k == kind))
    }

    /// The connection ended under the call and wants a new one.
    pub(super) fn lost(&self) -> bool {
        matches!(self, Self::Lost(e) if e.kind == capnp::ErrorKind::Disconnected)
    }

    /// The module's own door answered (not the empty one): no notice, no "not set up yet" or "unavailable" refusal.
    pub(super) fn is_the_module(&self) -> bool {
        match self {
            Self::Page(s) => s.notice.is_none(),
            Self::Refused(r) => {
                !r.kind.ends_with("-not-set-up-yet") && !r.kind.ends_with("-unavailable")
            }
            Self::Done | Self::Lost(_) => false,
        }
    }
}

fn error_of(error: capnp::Error) -> Got {
    match Problem::from_error(&error) {
        Some(p) => Got::Refused(Refused {
            kind: p.problem_type,
            status: p.status,
            detail: p.detail,
        }),
        None => Got::Lost(error),
    }
}

/// Connect to `socket`, trying again until the service listens.
pub(super) async fn up(socket: &Path) -> Connection<form_source::Client> {
    let end = Instant::now() + PATIENCE;
    loop {
        match connect::<form_source::Client>(socket).await {
            Ok(connection) => return connection,
            Err(e) if Instant::now() > end => panic!("nothing listens on the socket: {e}"),
            Err(_) => tokio::time::sleep(Duration::from_millis(10)).await,
        }
    }
}

/// Run `f` on a runtime and `LocalSet` of its own (the client side of capnp-rpc).
pub(super) fn block_on<F: Future>(f: F) -> F::Output {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime");
    tokio::task::LocalSet::new().block_on(&runtime, f)
}

/// Poll `ready` until it says yes.
///
/// # Panics
/// It never does within [`PATIENCE`].
pub(super) async fn until(what: &str, mut ready: impl AsyncFnMut() -> bool) {
    let end = Instant::now() + PATIENCE;
    while !ready().await {
        assert!(Instant::now() < end, "waited in vain for: {what}");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

pub(super) async fn page(c: &form_source::Client, form: &str) -> Got {
    let mut req = c.page_request();
    req.get().set_form(form);
    let read = async {
        let r = req.send().promise.await?;
        let answer = r.get()?;
        let page = answer.get_page()?;
        let notice = if page.has_notice() {
            let n = page.get_notice()?;
            Some((n.get_kind()?.to_string()?, n.get_text()?.to_string()?))
        } else {
            None
        };
        Ok::<_, capnp::Error>(Seen {
            records: page.get_records()?.len() as usize,
            next_empty: answer.get_next()?.get_opaque()?.is_empty(),
            has_total: page.get_has_total() || page.get_has_estimate(),
            notice,
        })
    };
    read.await.map_or_else(error_of, Got::Page)
}

/// The problem of a refused write.
fn problem_of(p: fs_interfaces::common_capnp::problem::Reader<'_>) -> capnp::Result<Refused> {
    Ok(Refused {
        kind: p.get_type()?.to_string()?,
        status: p.get_status(),
        detail: p.get_detail()?.to_string()?,
    })
}

/// The answer of a write that is `failed` + `problem`.
macro_rules! written {
    ($call:expr) => {
        match $call.send().promise.await {
            Ok(r) => match r.get() {
                Ok(a) if a.get_failed() => a
                    .get_problem()
                    .and_then(problem_of)
                    .map_or_else(error_of, Got::Refused),
                Ok(_) => Got::Done,
                Err(e) => error_of(e),
            },
            Err(e) => error_of(e),
        }
    };
}

pub(super) async fn invoke(c: &form_source::Client, command: &str) -> Got {
    let mut req = c.invoke_request();
    req.get().set_command(command);
    written!(req)
}

pub(super) async fn invoke_if(c: &form_source::Client, command: &str) -> Got {
    let mut req = c.invoke_if_request();
    req.get().set_command(command);
    written!(req)
}

pub(super) async fn revert(c: &form_source::Client) -> Got {
    written!(c.revert_request())
}

/// A call whose answer is an error or "done".
fn plain<T>(r: Result<T, capnp::Error>) -> Got {
    r.map_or_else(error_of, |_| Got::Done)
}

/// The read and administration calls that have no answer of their own before "me".
pub(super) async fn the_rest(c: &form_source::Client) -> Vec<(&'static str, Got)> {
    vec![
        ("blob", plain(c.blob_request().send().promise.await)),
        ("changes", plain(c.changes_request().send().promise.await)),
        (
            "introduce",
            plain(c.introduce_request().send().promise.await),
        ),
        ("tree", plain(c.tree_request().send().promise.await)),
        ("watch", plain(c.watch_request().send().promise.await)),
    ]
}

/// The level and the provider `hello` says.
pub(super) async fn hello(c: &form_source::Client) -> Result<(u32, String), capnp::Error> {
    let r = c.hello_request().send().promise.await?;
    let a = r.get()?;
    Ok((a.get_level(), a.get_provider()?.to_string()?))
}
