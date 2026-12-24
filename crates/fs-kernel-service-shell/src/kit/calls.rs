//! The calls of a row: a client of the service under test and what each call answered.
//!
//! Pattern: Test double helpers (Adapter over the generated client).

use std::path::Path;
use std::time::Duration;

use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_rpc::{Connection, Problem, Reach, connect};

use crate::edge_way;

/// What a refused call carried: the type of the problem and its status.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Refused {
    pub(crate) problem: String,
    pub(crate) status: u16,
}

impl Refused {
    pub(crate) fn of(e: &capnp::Error) -> Self {
        let p = Problem::from_error(e).expect("the refusal is a problem");
        Self {
            problem: p.problem_type,
            status: p.status,
        }
    }

    pub(crate) fn new(problem: &str, status: u16) -> Self {
        Self {
            problem: problem.to_owned(),
            status,
        }
    }
}

/// What a page answered.
#[derive(Debug)]
pub(crate) struct Seen {
    pub(crate) records: usize,
    pub(crate) next: String,
    pub(crate) has_total: bool,
    pub(crate) notice: Option<(String, String)>,
}

/// The way to a socket of a row: the way of this system and the path of the row's temporary folder (always text).
pub(crate) fn reach_of(socket: &Path) -> Reach {
    Reach::named(
        edge_way(),
        socket.to_str().expect("the socket of a row is text"),
    )
}

/// Connect, waiting a little for the socket (the service starts on its own thread).
pub(crate) async fn client(socket: &Path) -> Connection<form_source::Client> {
    let reach = reach_of(socket);
    for _ in 0..500 {
        if let Ok(c) = connect::<form_source::Client>(&reach).await {
            return c;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the service never listened on {}", socket.display());
}

/// A page asked after the source has ANSWERED: while its first ask is still in flight the door says `unavailable` (not an answer of
/// the script), so that one answer is asked again, bounded, no sleep beyond the poll step.
///
/// # Panics
/// The source did not settle within 10 seconds.
pub(crate) async fn page_settled(
    door: &form_source::Client,
    form: &str,
    unavailable: &str,
) -> Result<Seen, Refused> {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        let got = page(door, form).await;
        if !matches!(&got, Err(r) if r.problem == unavailable) {
            return got;
        }
        assert!(
            std::time::Instant::now() < end,
            "the source never settled for {form}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
}

pub(crate) async fn page(door: &form_source::Client, form: &str) -> Result<Seen, Refused> {
    let mut req = door.page_request();
    req.get().set_form(form);
    let response = req.send().promise.await.map_err(|e| refused(&e))?;
    let read = || -> capnp::Result<Seen> {
        let answer = response.get()?;
        let page = answer.get_page()?;
        let notice = if page.has_notice() {
            let n = page.get_notice()?;
            Some((n.get_kind()?.to_string()?, n.get_text()?.to_string()?))
        } else {
            None
        };
        Ok(Seen {
            records: page.get_records()?.len() as usize,
            next: String::from_utf8_lossy(answer.get_next()?.get_opaque()?).into_owned(),
            has_total: page.get_has_total(),
            notice,
        })
    };
    Ok(read().expect("the page reads"))
}

fn refused(e: &capnp::Error) -> Refused {
    if e.kind == capnp::ErrorKind::Disconnected {
        return Refused::new("disconnected", 0);
    }
    Refused::of(e)
}

/// `Ok(level, provider)` of `hello`, or why not.
pub(crate) async fn hello(c: &form_source::Client) -> Result<(u32, String), Refused> {
    let r = c
        .hello_request()
        .send()
        .promise
        .await
        .map_err(|e| refused(&e))?;
    let a = r.get().expect("hello reads");
    Ok((
        a.get_level(),
        a.get_provider()
            .expect("provider")
            .to_string()
            .expect("provider text"),
    ))
}

/// What a write answered: `failed` + problem (a write that did not fail is a row failure), or the error of the call.
macro_rules! written {
    ($answer:expr) => {
        match $answer {
            Ok(r) => {
                let a = r.get().expect("the answer reads");
                assert!(a.get_failed(), "a write before \"me\" must not succeed");
                let p = a.get_problem().expect("problem");
                Refused::new(
                    &p.get_type().expect("type").to_string().expect("text"),
                    p.get_status(),
                )
            }
            Err(e) => refused(&e),
        }
    };
}

/// Every call that has no module behind it, with what it answered: the writes carry `failed` + problem, the rest an error.
pub(crate) async fn all_refusals(c: &form_source::Client, commands: &[&str]) -> Vec<Refused> {
    let mut got = Vec::new();
    for command in commands {
        let mut req = c.invoke_request();
        req.get().set_command(command);
        got.push(written!(req.send().promise.await));
        let mut req = c.invoke_if_request();
        req.get().set_command(command);
        got.push(written!(req.send().promise.await));
        let mut req = c.invoke_by_request();
        req.get().set_command(command);
        got.push(written!(req.send().promise.await));
    }
    got.push(written!(c.revert_request().send().promise.await));
    got.push(error_of(c.blob_request().send().promise.await));
    got.push(error_of(c.changes_request().send().promise.await));
    got.push(error_of(c.tree_request().send().promise.await));
    got.push(error_of(c.introduce_request().send().promise.await));
    got.push(error_of(c.watch_request().send().promise.await));
    got
}

fn error_of<T>(answer: Result<T, capnp::Error>) -> Refused {
    refused(&answer.err().expect("the call is refused"))
}
