//! What the rows of the socket link share: names, a runtime, a place and a router of `packages`.
//!
//! Pattern: Test double (Object Mother).

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use fs_kernel_interfaces::module::PageQuery;
use fs_kernel_interfaces::object::{
    Disclosure, Dispatch, Keyed as _, Node, ObjectRef, Router, TreeAsk,
};
use fs_kernel_types::{CheckedName as _, ProviderName};
use tempfile::TempDir;

use super::neighbours::links;
use super::pairs::Pairs;
use super::reads_at::ReadsAt;
use super::test_shelf::OFFER;
use crate::KindSet;
use crate::typed_support::kind;

pub(super) const LIST: &str = "answer_ms = 5000\n[[pair]]\nreader = \"packages\"\nneighbour = \"catalog\"\n\
                    kinds = [\"SoftwareOffer\", \"Extra\"]\n";

pub(super) fn name(word: &str) -> ProviderName {
    ProviderName::parse(word).expect("a name")
}

pub(super) fn kinds(words: &[&str]) -> KindSet {
    KindSet::of(words.iter().map(|w| kind(w)))
}

pub(super) fn run<F: Future>(f: F) -> F::Output {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime");
    tokio::task::LocalSet::new().block_on(&runtime, f)
}

pub(super) fn socket() -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("catalog.sock");
    (dir, path)
}

pub(super) fn catalog_reads() -> [ReadsAt; 1] {
    [ReadsAt::new(name("catalog"), kinds(&[OFFER]))]
}

/// The socket router of `packages`, its neighbour at `path`, and the lines it reported.
pub(super) fn linked_to(path: &Path, list: &str) -> (Router, Rc<RefCell<Vec<String>>>) {
    let lines = Rc::new(RefCell::new(Vec::new()));
    let told = lines.clone();
    let path = path.to_path_buf();
    let router = links(
        &Pairs::parse(list).expect("the list reads"),
        &name("packages"),
        &catalog_reads(),
        &|_| Some(crate::way::test_at(&path)),
        &(Rc::new(move |line: &str| told.borrow_mut().push(line.to_owned())) as Rc<dyn Fn(&str)>),
    )
    .expect("a router");
    (router, lines)
}

pub(super) fn query() -> PageQuery {
    let mut query = PageQuery::default();
    "offer@1.0.0".clone_into(&mut query.form);
    query
}

pub(super) fn ask(root: &str) -> TreeAsk {
    TreeAsk::new(
        &ObjectRef::new(kind(OFFER), root),
        "offer@1.0.0",
        3,
        Disclosure::only(["name"]),
    )
}

pub(super) async fn tree_of(link: &dyn Dispatch) -> Result<Node, String> {
    link.tree(ask("root"))
        .await
        .map_err(|no| no.kind().key().to_owned())
}
