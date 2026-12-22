//! The borders of the door (S-6): every caller text of a `FormSource` capability (linked in and on a socket) has a bound,
//! at the bound it passes, one more is refused whole. The linked `Link`: `guarded_bounds_linked.rs`.
//!
//! Pattern: Test; one table of rows.
#![cfg(unix)]
#![allow(clippy::cast_possible_truncation)]

mod guarded_support;
#[path = "guarded_support/link.rs"]
mod link;
mod reach_support;
mod typed_support;

use fs_kernel_interfaces::formsource_capnp::{form_source, value};
use fs_rpc::Problem;
use guarded_support::client::{ports, run};
use guarded_support::held::Held;
use guarded_support::{CREATE, Notes, Rules};
use link::BOTH;

const BAD: &str = "form-source-bad-arguments";
const NAME: usize = 256;
const CURSOR: usize = 4096;
const ARGS: usize = 256;

fn long(len: usize) -> String {
    "x".repeat(len)
}

fn notes() -> Held<Notes> {
    Held::new(Notes::new(Rules::default()), ports())
}

fn values(mut out: capnp::struct_list::Builder<'_, value::Owned>, count: u32, path: &str) {
    for i in 0..count {
        let mut e = out.reborrow().get(i);
        e.set_path(path);
        e.set_text("v");
    }
}

fn bad(e: &capnp::Error) -> bool {
    Problem::from_error(e).is_some_and(|p| p.problem_type == BAD)
}

/// Send `$req`: was it refused as bad arguments (an exception, or the problem of a write)?
macro_rules! refused {
    ($req:expr) => {
        match $req.send().promise.await {
            Ok(_) => false,
            Err(e) => bad(&e),
        }
    };
}

macro_rules! refused_write {
    ($req:expr) => {
        match $req.send().promise.await {
            Ok(r) => {
                let a = r.get().unwrap();
                a.get_failed() && a.get_problem().unwrap().get_type().unwrap() == BAD
            }
            Err(e) => bad(&e),
        }
    };
}

/// The rows of the wire: what, its bound.
const WIRE: [(&str, usize); 19] = [
    ("page.form", NAME),
    ("page.scope", NAME),
    ("page.cursor", CURSOR),
    ("blob.record", NAME),
    ("blob.field", NAME),
    ("invoke.record", NAME),
    ("invoke.args", ARGS),
    ("invoke.path", NAME),
    ("invokeIf.record", NAME),
    ("invokeIf.expect", NAME),
    ("invokeIf.run", NAME),
    ("invokeIf.step", NAME),
    ("revert.run", NAME),
    ("revert.step", NAME),
    ("changes.run", NAME),
    ("changes.scope", NAME),
    ("changes.cursor", CURSOR),
    ("watch.form", NAME),
    ("watch.scope", NAME),
];

/// One call whose text (or argument count) `what` is `len` long.
async fn call(c: &form_source::Client, what: &str, len: usize) -> bool {
    let text = long(len);
    let (method, part) = what.split_once('.').unwrap();
    let of = |name: &str| if part == name { text.as_str() } else { "" };
    match method {
        "page" => {
            let mut req = c.page_request();
            req.get().set_form(of("form"));
            req.get().set_scope(of("scope"));
            req.get().init_cursor().set_opaque(of("cursor").as_bytes());
            refused!(req)
        }
        "blob" => {
            let mut req = c.blob_request();
            req.get().set_record(of("record"));
            req.get().set_field(of("field"));
            refused!(req)
        }
        "invoke" => {
            let mut req = c.invoke_request();
            req.get().set_command(CREATE);
            req.get().set_record(of("record"));
            let count = if part == "args" { len as u32 } else { 1 };
            let path = if part == "path" {
                text.as_str()
            } else {
                "text"
            };
            values(req.get().init_args(count), count, path);
            refused_write!(req)
        }
        "invokeIf" => {
            let mut req = c.invoke_if_request();
            req.get().set_command(CREATE);
            req.get().set_record(of("record"));
            req.get().set_expect(of("expect"));
            let mut step = req.get().init_step();
            step.set_run(of("run"));
            step.set_step(of("step"));
            refused_write!(req)
        }
        "revert" => {
            let mut req = c.revert_request();
            req.get().init_change().set_lo(1);
            let mut step = req.get().init_step();
            step.set_run(of("run"));
            step.set_step(of("step"));
            refused_write!(req)
        }
        "changes" => {
            let mut req = c.changes_request();
            req.get().set_run(of("run"));
            req.get().set_scope(of("scope"));
            req.get().init_cursor().set_opaque(of("cursor").as_bytes());
            refused!(req)
        }
        _ => {
            let mut req = c.watch_request();
            req.get().set_form(of("form"));
            req.get().set_scope(of("scope"));
            refused!(req)
        }
    }
}

#[test]
fn every_caller_text_of_the_wire_has_its_border() {
    run(async {
        for link in BOTH {
            let g = notes();
            let (c, _keep) = link.open(&g, None).await;
            let mut wrong = Vec::new();
            for (what, max) in WIRE {
                if call(&c, what, max).await {
                    wrong.push(format!("{what}: {max} refused"));
                }
                let before = (
                    g.core().sent.borrow().len(),
                    g.core().queries.borrow().len(),
                );
                if !call(&c, what, max + 1).await {
                    wrong.push(format!("{what}: {} taken", max + 1));
                }
                let after = (
                    g.core().sent.borrow().len(),
                    g.core().queries.borrow().len(),
                );
                assert_eq!(before, after, "{link:?} {what}: refused whole");
            }
            assert_eq!(wrong, Vec::<String>::new(), "{link:?}");
        }
    });
}
