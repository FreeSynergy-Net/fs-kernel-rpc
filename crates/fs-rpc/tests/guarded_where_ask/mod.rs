//! The wire side of `guarded_where.rs`: one `page` call and its whole answer (split, 300-line rule).
//!
//! Pattern: Test helper (Object Mother) - the tests ask in one line.

use crate::filter_support::*;
use fs_kernel_interfaces::common_capnp::condition_spec;
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::object::ConditionSpec;
use fs_rpc::Problem;

/// The WHOLE answer of one `page` call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Got {
    pub records: Vec<(String, Vec<(String, String)>)>,
    pub total: Option<u64>,
    pub estimate: Option<u64>,
    pub may: usize,
    pub next: Vec<u8>,
}

impl Got {
    pub fn ids(&self) -> Vec<&str> {
        self.records.iter().map(|r| r.0.as_str()).collect()
    }
}

pub fn write(mut out: condition_spec::Builder<'_>, spec: &ConditionSpec) {
    out.set_kind(spec.kind.as_str());
    let mut args = out.reborrow().init_args(spec.args.len() as u32);
    for (i, a) in (0..).zip(&spec.args) {
        let mut e = args.reborrow().get(i);
        e.set_path(a.path.as_str());
        e.set_text(a.text.as_str());
    }
    let mut parts = out.init_parts(spec.parts.len() as u32);
    for (i, part) in (0..).zip(&spec.parts) {
        write(parts.reborrow().get(i), part);
    }
}

pub async fn page(
    c: &form_source::Client,
    form: &str,
    spec: Option<&ConditionSpec>,
    limit: u32,
    cursor: &[u8],
) -> Result<Got, String> {
    let mut req = c.page_request();
    req.get().set_form(form);
    req.get().set_limit(limit);
    req.get().init_cursor().set_opaque(cursor);
    if let Some(spec) = spec {
        write(req.get().init_where(), spec);
    }
    let r = match req.send().promise.await {
        Ok(r) => r,
        Err(e) => return Err(Problem::from_error(&e).expect("a problem").problem_type),
    };
    let r = r.get().unwrap();
    let p = r.get_page().unwrap();
    let text = |t: capnp::Result<capnp::text::Reader<'_>>| t.unwrap().to_string().unwrap();
    Ok(Got {
        records: p
            .get_records()
            .unwrap()
            .iter()
            .map(|r| {
                let values = r.get_values().unwrap();
                let values = values
                    .iter()
                    .map(|v| (text(v.get_path()), text(v.get_text())));
                (text(r.get_id()), values.collect())
            })
            .collect(),
        total: p.get_has_total().then(|| p.get_total()),
        estimate: p.get_has_estimate().then(|| p.get_total_estimated()),
        may: p.get_may().unwrap().len() as usize,
        next: r.get_next().unwrap().get_opaque().unwrap().to_vec(),
    })
}

/// Every page of one `where`, following the cursors.
pub async fn all(c: &form_source::Client, spec: &ConditionSpec, limit: u32) -> Vec<Got> {
    let (mut out, mut cursor) = (Vec::new(), Vec::new());
    for _ in 0..1_000 {
        let got = page(c, SHELF, Some(spec), limit, &cursor)
            .await
            .expect("a page");
        cursor.clone_from(&got.next);
        out.push(got);
        if cursor.is_empty() {
            return out;
        }
    }
    panic!("the cursor never ends");
}

pub fn ids(pages: &[Got]) -> Vec<String> {
    pages
        .iter()
        .flat_map(|p| &p.records)
        .map(|r| r.0.clone())
        .collect()
}

pub async fn first(c: &form_source::Client, spec: &ConditionSpec) -> Got {
    page(c, SHELF, Some(spec), 10, b"").await.expect("a page")
}
