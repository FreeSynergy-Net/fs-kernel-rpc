//! A `where` as the tests of `Guarded` write it, and one `page` call with it.
//!
//! Pattern: Test helper (Builder of the wire value).

use fs_interfaces::common_capnp::condition_spec;
use fs_interfaces::formsource_capnp::form_source;
use fs_rpc::{Guarded, Problem, READ_COMMAND};

use super::client::{connect, invoke};
use super::{CREATE, Rules};

pub const FORM: &str = "notes@1.0.0";

/// A kind, arguments, parts.
pub struct Spec(
    pub &'static str,
    pub Vec<(&'static str, &'static str)>,
    pub Vec<Spec>,
);

pub fn leaf(kind: &'static str) -> Spec {
    Spec(kind, Vec::new(), Vec::new())
}

fn write(mut out: condition_spec::Builder<'_>, spec: &Spec) {
    out.set_kind(spec.0);
    let mut args = out
        .reborrow()
        .init_args(u32::try_from(spec.1.len()).unwrap());
    for (i, (path, text)) in (0..).zip(&spec.1) {
        let mut a = args.reborrow().get(i);
        a.set_path(*path);
        a.set_text(*text);
    }
    let mut parts = out.init_parts(u32::try_from(spec.2.len()).unwrap());
    for (i, part) in (0..).zip(&spec.2) {
        write(parts.reborrow().get(i), part);
    }
}

/// What the tests read of an answer.
#[derive(Debug, PartialEq, Eq)]
pub struct Got {
    pub ids: Vec<String>,
    /// `next` is not empty.
    pub more: bool,
    /// The page says a total or an estimate.
    pub counted: bool,
}

/// One `page` call, or the type of the problem.
pub async fn ask(c: &form_source::Client, spec: Option<&Spec>) -> Result<Got, String> {
    let mut req = c.page_request();
    req.get().set_form(FORM);
    if let Some(spec) = spec {
        write(req.get().init_where(), spec);
    }
    match req.send().promise.await {
        Ok(r) => {
            let r = r.get().unwrap();
            let page = r.get_page().unwrap();
            Ok(Got {
                ids: page
                    .get_records()
                    .unwrap()
                    .iter()
                    .map(|r| r.get_id().unwrap().to_string().unwrap())
                    .collect(),
                more: !r.get_next().unwrap().get_opaque().unwrap().is_empty(),
                counted: page.get_has_total() || page.get_has_estimate(),
            })
        }
        Err(e) => Err(Problem::from_error(&e).expect("a problem").problem_type),
    }
}

pub async fn two_notes<M: fs_interfaces::module::ModuleCore>(
    rules: &Rules,
    g: &mut Guarded<M>,
) -> form_source::Client {
    let alice = connect(g, "alice");
    invoke(&alice, CREATE, "", &[("text", "one"), ("secret", "s1")]).await;
    invoke(&alice, CREATE, "", &[("text", "two"), ("secret", "s2")]).await;
    rules.asked.lock().unwrap().clear();
    alice
}

/// How often the rules were asked the read right.
pub fn reads(rules: &Rules) -> usize {
    let asked = rules.asked.lock().unwrap();
    asked.iter().filter(|a| a.command == READ_COMMAND).count()
}
