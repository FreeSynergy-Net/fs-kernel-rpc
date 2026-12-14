//! Helpers of the tests of `NotSetUpYet`: the waiting door, one connection, what a call came to.
//!
//! Pattern: Test double helpers - in-process, no socket.
#![allow(dead_code, clippy::field_reassign_with_default)]

use capnp::capability::FromClientHook;
use fs_interfaces::formsource_capnp::form_source;
use fs_interfaces::owner::OwnerProblem;
use fs_rpc::{Caller, Guarded, NotSetUpYet, PerConnection, Problem, ProviderName};
use fs_types::CheckedName;

use crate::guarded_support::client::ports;
use crate::guarded_support::{CREATE, Notes, Rules};

pub type Door = NotSetUpYet<Guarded<Notes>>;

pub fn door() -> Door {
    NotSetUpYet::new(ProviderName::parse("test.waiting").expect("a provider"))
}

pub fn connect(door: &mut Door, who: &str) -> form_source::Client {
    FromClientHook::new(door.bootstrap(&Caller::new(who, None)).hook)
}

pub fn no_me() -> OwnerProblem {
    OwnerProblem::NoMe {
        hint: "not yet".into(),
    }
}

pub fn unreachable() -> OwnerProblem {
    OwnerProblem::Unreachable {
        reason: "down".into(),
    }
}

/// The module's own door, with the rules of the notes module: Alice may create, Bob may not set what he does not own.
pub fn module_doors() -> Guarded<Notes> {
    Guarded::new(Notes::new(Rules::default()), ports())
}

/// What a call answered, reduced to the kind word and the status of its problem.
#[derive(Debug, PartialEq, Eq)]
pub struct Said(pub String, pub u16);

pub fn said_of(error: &capnp::Error) -> Said {
    let p = Problem::from_error(error).expect("the error carries a problem");
    Said(p.problem_type, p.status)
}

pub fn refused(kind: &str, status: u16) -> Said {
    Said(format!("form-source-{kind}"), status)
}

pub async fn read(c: &form_source::Client) -> Result<(usize, String, String, bool), capnp::Error> {
    let mut req = c.page_request();
    req.get().set_form("notes@1.0.0");
    let r = req.send().promise.await?;
    let page = r.get()?.get_page()?;
    let (kind, text) = if page.has_notice() {
        let n = page.get_notice()?;
        (n.get_kind()?.to_string()?, n.get_text()?.to_string()?)
    } else {
        (String::new(), String::new())
    };
    let next_empty = r.get()?.get_next()?.get_opaque()?.is_empty();
    Ok((page.get_records()?.len() as usize, kind, text, next_empty))
}

/// The problem of a refused write (`failed` + `problem`), whichever write call it came from.
pub fn failed_with(
    failed: bool,
    problem: capnp::Result<fs_interfaces::common_capnp::problem::Reader<'_>>,
) -> Said {
    assert!(failed, "a write before me must fail");
    let p = problem.unwrap();
    Said(p.get_type().unwrap().to_string().unwrap(), p.get_status())
}

/// A call that answered without an error is "answered" (it must not); an error is read as its problem.
pub fn plain<T>(r: Result<T, capnp::Error>) -> Said {
    r.map_or_else(|e| said_of(&e), |_| Said("answered".into(), 200))
}

/// What `invoke` answered.
pub async fn write(c: &form_source::Client) -> Result<Said, capnp::Error> {
    let mut req = c.invoke_request();
    req.get().set_command(CREATE);
    let r = req.send().promise.await?;
    let a = r.get()?;
    Ok(failed_with(a.get_failed(), a.get_problem()))
}

/// Every call but `hello` and `page`: each is refused, none is answered.
pub async fn the_other_calls(c: &form_source::Client) -> Vec<(&'static str, Said)> {
    let invoke = write(c).await.unwrap_or_else(|e| said_of(&e));
    let mut req = c.invoke_if_request();
    req.get().set_command(CREATE);
    let invoke_if = match req.send().promise.await {
        Ok(r) => failed_with(
            r.get().unwrap().get_failed(),
            r.get().unwrap().get_problem(),
        ),
        Err(e) => said_of(&e),
    };
    let revert = match c.revert_request().send().promise.await {
        Ok(r) => failed_with(
            r.get().unwrap().get_failed(),
            r.get().unwrap().get_problem(),
        ),
        Err(e) => said_of(&e),
    };
    vec![
        ("invoke", invoke),
        ("invokeIf", invoke_if),
        ("revert", revert),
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
