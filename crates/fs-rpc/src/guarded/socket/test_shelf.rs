//! The published module of the socket link rows, and a neighbour served on a real socket (or named pipe).
//!
//! Pattern: Test double (Fake module) + RAII (a served neighbour on a thread of its own, gone when stopped).
#![allow(
    clippy::unused_async_trait_impl,
    clippy::unnecessary_literal_bound,
    clippy::result_large_err
)]

use std::path::{Path, PathBuf};
use std::thread::JoinHandle;

use fs_kernel_interfaces::module::kinds;
use fs_kernel_interfaces::module::{
    Actor, AnsweredType, Applied, Blob, ChangeFeed, ChangePage, ChangesQuery, ClearedRevert,
    Context, Declaration, ModuleCore, ModuleRead, Page, PageQuery, RecordView, Refusal,
    RightsRules, StepRef, TargetType, Value,
};
use fs_kernel_interfaces::object::Stamped;
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_rights::RecordKinds;
use fs_kernel_types::{KindName, Utc};
use tokio::sync::oneshot;

use crate::typed_support::{AllowAll, kind};
use crate::{
    FixedPerson, Guarded, NeighbourRead, NoPermits, PerConnection, Ports, ReaderList, serve_callers,
};
use fs_kernel_way::Caller;

pub(super) const OFFER: &str = "SoftwareOffer";
const OWNER: &str = "urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e01";

struct AllOffers;

impl RecordKinds for AllOffers {
    fn kind_of(&self, _: &str) -> Option<KindName> {
        Some(kind(OFFER))
    }
}

/// Two offers, `leaf` below `root`. `echo`: whether a page says which type answered.
pub(super) struct Shelf {
    echo: bool,
    declared: Declaration,
}

fn record(id: &str, parent: &str) -> RecordView {
    let mut r = RecordView::default();
    id.clone_into(&mut r.id);
    r.may = vec!["offer.take".to_owned()];
    r.values = vec![Value::new("name", id), Value::new("title", "t")];
    if !parent.is_empty() {
        r.values.push(Value::new("parent", parent));
    }
    r
}

impl ModuleRead for Shelf {
    fn level(&self) -> u32 {
        3
    }
    fn provider(&self) -> &str {
        "catalog"
    }
    fn rules(&self) -> &dyn RightsRules {
        &AllowAll
    }
    fn declared(&self) -> &Declaration {
        &self.declared
    }
    async fn page(&self, _: &Context, query: PageQuery) -> Result<Page, Refusal> {
        let mut page = Page::default();
        page.records = vec![record("root", ""), record("leaf", "root")];
        page.total = Some(2);
        if self.echo {
            page.answered =
                AnsweredType::read(query.source_type.as_ref().map_or("", TargetType::as_str));
        }
        Ok(page)
    }
    async fn blob(&self, _: &Context, _: &str, _: &str) -> Result<Blob, Refusal> {
        Err(Refusal::saying(&kinds::UNSUPPORTED, "no blob"))
    }
    async fn changes(&self, _: &Context, _: ChangesQuery) -> Result<ChangePage, Refusal> {
        Ok(ChangePage::default())
    }
    fn feed(&self, _: ChangeFeed) {}
}

impl ModuleCore for Shelf {
    async fn apply(&self, _: &Stamped) -> Result<Applied, Refusal> {
        Err(Refusal::saying(&kinds::UNSUPPORTED, "read only"))
    }
    async fn command_of(&self, _: &Context, _: &str) -> Result<Option<String>, Refusal> {
        Ok(None)
    }
    async fn revert(&self, _: ClearedRevert<'_>, _: StepRef, _: Utc) -> Result<Applied, Refusal> {
        Err(Refusal::saying(&kinds::UNSUPPORTED, "read only"))
    }
}

/// The door of the shelf: it publishes the offers to `packages`.
pub(super) fn door(echo: bool) -> Guarded<Shelf> {
    let ports = Ports::new(|_: &Caller| Actor::Person, FixedPerson(person(OWNER)))
        .with_permits(NeighbourRead(NoPermits));
    let shelf = Shelf {
        echo,
        declared: Declaration::default(),
    };
    Guarded::new(shelf, ports)
        .publishes(fs_kernel_rights::KindSet::of([kind(OFFER)]), AllOffers)
        .readable_by(ReaderList::parse(["packages"]).expect("a name"))
}

/// A neighbour served at a path until [`stop`](Self::stop).
pub(super) struct Served {
    stop: oneshot::Sender<()>,
    thread: JoinHandle<()>,
}

impl Served {
    /// Serve what `build` makes (on the serving thread) at `path`; returns once the socket is bound.
    pub(super) fn at<P: PerConnection + 'static>(
        path: &Path,
        build: impl FnOnce() -> P + Send + 'static,
    ) -> Self {
        let (stop, stopped) = oneshot::channel::<()>();
        let (bound, ready) = std::sync::mpsc::channel();
        let path: PathBuf = path.to_path_buf();
        let thread = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("a runtime");
            tokio::task::LocalSet::new().block_on(&runtime, async {
                let socket = at(&path).listen().await.expect("bind");
                bound.send(()).expect("the test waits");
                let until = async {
                    let _ = stopped.await;
                };
                serve_callers(socket, build(), until).await.expect("serve");
            });
        });
        ready.recv().expect("bound");
        Self { stop, thread }
    }

    pub(super) fn stop(self) {
        let _ = self.stop.send(());
        self.thread.join().expect("the neighbour ends");
    }
}

/// The place at `path` on the OS way of the test platform.
fn at(path: impl AsRef<std::path::Path>) -> crate::Reach {
    crate::way::test_at(path)
}
