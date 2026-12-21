//! A bus that refuses everything: the rules of a record are answered from facts, never from a link.
//!
//! Pattern: Null Object (refusing) - a rule that tried to read through the bus would get `forbidden`, never a pass.

use fs_kernel_interfaces::module::{Applied, Page, PageQuery, Refusal, kinds};
use fs_kernel_interfaces::object::{Command, Dispatch, KindName, Node, Reply, TreeAsk};

pub(crate) struct NoBus;

fn denied() -> Refusal {
    Refusal::saying(&kinds::FORBIDDEN, "a record rule reads no link")
}

impl Dispatch for NoBus {
    fn send(&self, _: Command) -> Reply<'_, Applied> {
        Box::pin(async { Err(denied()) })
    }

    fn page<'a>(&'a self, _: &'a KindName, _: PageQuery) -> Reply<'a, Page> {
        Box::pin(async { Err(denied()) })
    }

    fn tree(&self, _: TreeAsk) -> Reply<'_, Node> {
        Box::pin(async { Err(denied()) })
    }
}
