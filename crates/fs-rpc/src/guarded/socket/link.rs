//! One read link over a socket.
//!
//! Pattern: Protection Proxy over the ONE link standard (`Dispatch`/`Link`), the Remote Proxy twin of
//! [`Reader`](super::super::Reader): the same refusal words, the same cut of a page.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use fs_kernel_interfaces::module::{Applied, Page, PageQuery, Refusal, TargetType, kinds};
use fs_kernel_interfaces::object::{
    Command, Dispatch, Keyed, Link, Node, Proof, ProofAsk, Redeem, Reply, Sight, TreeAsk,
};
use fs_kernel_rights::KindSet;
use fs_kernel_types::{CheckedName as _, KindName, ProviderName};

use super::super::reader::refused;
use super::dial::Dial;
use super::{decode, encode};

/// Pattern: Protection Proxy - the read-only face of a neighbour that runs as its own process.
pub(super) struct SocketLink {
    key: String,
    kinds: KindSet,
    dial: Dial,
}

impl SocketLink {
    pub(super) fn new(
        reader: &ProviderName,
        neighbour: &ProviderName,
        kinds: KindSet,
        socket: Option<PathBuf>,
        limit: Duration,
        report: Rc<dyn Fn(&str)>,
    ) -> Self {
        let line = format!(
            "{} reads {} over its socket on the person's seat (until step 2)",
            reader.as_str(),
            neighbour.as_str()
        );
        Self {
            key: neighbour.as_str().to_owned(),
            kinds,
            dial: Dial::new(socket, limit, line, report),
        }
    }

    async fn read_page(&self, query: PageQuery) -> Result<Page, Refusal> {
        let request = &query;
        let page = self
            .dial
            .ask(async |client| {
                let mut ask = client.page_request();
                encode::page(ask.get(), request)?;
                let answer = ask.send().promise.await?;
                decode::page(answer.get()?)
            })
            .await?;
        // The door of the neighbour holds a socket asker to nothing: a page that does not say it is of the kind asked is
        // not taken. An empty page that says why (waiting for "me") holds nothing.
        if !(page.records.is_empty() && page.notice.is_some()) {
            query.admit(&page.answered)?;
        }
        Ok(page)
    }

    async fn read_tree(&self, ask: TreeAsk) -> Result<Node, Refusal> {
        let request = &ask;
        let node = self
            .dial
            .ask(async |client| {
                let mut call = client.tree_request();
                encode::tree(call.get().init_ask(), request);
                let answer = call.send().promise.await?;
                decode::node(answer.get()?.get_root()?)
            })
            .await?;
        decode::shown(node, &ask)
    }
}

impl Keyed for SocketLink {
    fn key(&self) -> &str {
        &self.key
    }
}

impl Dispatch for SocketLink {
    fn send(&self, _: Command) -> Reply<'_, Applied> {
        refused("read-only")
    }

    fn page<'a>(&'a self, kind: &'a KindName, mut query: PageQuery) -> Reply<'a, Page> {
        if !self.kinds.holds(kind) {
            return refused("not-read");
        }
        // As the linked link: the kind names the type of the ask, and another type in the ask fails closed.
        let of_kind = TargetType::parse(kind.as_str());
        match (&query.source_type, of_kind) {
            (Some(named), Some(kind)) if *named != kind => {
                return Box::pin(std::future::ready(Err(Refusal::saying(
                    &kinds::UNKNOWN_FORM,
                    "the type of the ask is not the kind read",
                ))));
            }
            (None, kind) => query.source_type = kind,
            _ => {}
        }
        Box::pin(self.read_page(query))
    }

    fn tree(&self, ask: TreeAsk) -> Reply<'_, Node> {
        if !self.kinds.holds(&ask.kind) {
            return refused("not-read");
        }
        Box::pin(self.read_tree(ask))
    }

    fn prove(&self, _: ProofAsk) -> Reply<'_, Proof> {
        refused("read-only")
    }

    fn redeem(&self, _: Redeem) -> Reply<'_, Sight> {
        refused("read-only")
    }
}

impl Link for SocketLink {
    fn kinds(&self) -> Vec<KindName> {
        self.kinds.iter().cloned().collect()
    }
}
