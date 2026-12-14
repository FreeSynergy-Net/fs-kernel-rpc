//! The door of a service whose module is not there yet: no data, no rules, nothing to guard.
//!
//! Pattern: Null Object (a `FormSource` server with no module behind it). Deviation: it is told, live, what to answer
//! (the `OwnerProblem` of the moment), and after the hand-over it says "connect again" on every call.
//!
//! Nothing here reaches a module, a store, a person or a rule: before "me" there is nothing to guard, so a call cannot
//! change anything. A read is an empty page with the notice (or a refusal), every other call is refused.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value
#![allow(clippy::unused_async_trait_impl)] // the generated server trait is async; nothing here awaits

use std::cell::RefCell;
use std::rc::Rc;

use fs_interfaces::formsource_capnp::form_source::{
    BlobParams, BlobResults, ChangesParams, ChangesResults, HelloParams, HelloResults,
    IntroduceParams, IntroduceResults, InvokeIfParams, InvokeIfResults, InvokeParams,
    InvokeResults, PageParams, PageResults, RevertParams, RevertResults, Server, TreeParams,
    TreeResults, WatchParams, WatchResults,
};
use fs_interfaces::module::{Page, Refusal};
use fs_interfaces::owner::OwnerProblem;
use fs_types::ProviderName;
use fs_types::contract_name::CheckedName;

use super::wire::{problem_of, refusal_error, write_cursor, write_page};

/// The contract level the empty door speaks: the plainest one, it has nothing else to offer.
const LEVEL: u32 = 1;

/// What the empty door answers right now. ONE closed set of two, matched only in this file.
pub(super) enum Said {
    /// The module waits for its owner: the problem of the moment decides what is answered.
    Waiting(OwnerProblem),
    /// The module's own doors were handed over: every call of an older connection says "connect again".
    Moved,
}

impl Said {
    /// The refusal of the moment, or `Disconnected` once the doors were handed over.
    fn refusal(&self) -> Result<Refusal, capnp::Error> {
        match self {
            Self::Waiting(problem) => Ok(problem.refusal()),
            Self::Moved => Err(disconnected()),
        }
    }
}

/// The error an older connection gets after the hand-over: fs-rpc's own client reads it as "the server went away" and
/// connects again.
fn disconnected() -> capnp::Error {
    capnp::Error::disconnected("handed over: connect again".to_owned())
}

/// Pattern: Null Object - one `FormSource` capability per connection, all sharing ONE [`Said`].
pub(super) struct EmptyDoor {
    provider: ProviderName,
    said: Rc<RefCell<Said>>,
}

impl EmptyDoor {
    pub(super) fn new(provider: ProviderName, said: Rc<RefCell<Said>>) -> Self {
        Self { provider, said }
    }

    /// The refusal of the moment as the error of a read.
    fn refused(&self) -> capnp::Error {
        match self.said.borrow().refusal() {
            Ok(refusal) => refusal_error(&refusal),
            Err(gone) => gone,
        }
    }
}

/// Answer a write the way the guarded door answers a refused one: `failed` and the problem (or `Disconnected`).
macro_rules! refuse_write {
    ($self:expr, $results:expr) => {{
        let refusal = $self.said.borrow().refusal()?;
        let mut out = $results.get();
        out.set_failed(true);
        problem_of(&refusal).write(out.init_problem());
        Ok(())
    }};
}

impl Server for EmptyDoor {
    async fn hello(
        self: Rc<Self>,
        _: HelloParams,
        mut results: HelloResults,
    ) -> Result<(), capnp::Error> {
        if matches!(*self.said.borrow(), Said::Moved) {
            return Err(disconnected());
        }
        let mut out = results.get();
        out.set_level(LEVEL);
        out.set_provider(self.provider.as_str());
        Ok(())
    }

    async fn page(
        self: Rc<Self>,
        _: PageParams,
        mut results: PageResults,
    ) -> Result<(), capnp::Error> {
        let page = match &*self.said.borrow() {
            Said::Moved => return Err(disconnected()),
            Said::Waiting(problem) => problem.notice().map(Page::noticed),
        };
        let Some(page) = page else {
            return Err(self.refused());
        };
        let mut out = results.get();
        write_page(out.reborrow().init_page(), &page);
        out.set_type("");
        write_cursor(out.init_next(), &page.next);
        Ok(())
    }

    async fn tree(self: Rc<Self>, _: TreeParams, _: TreeResults) -> Result<(), capnp::Error> {
        Err(self.refused())
    }

    async fn blob(self: Rc<Self>, _: BlobParams, _: BlobResults) -> Result<(), capnp::Error> {
        Err(self.refused())
    }

    async fn invoke(
        self: Rc<Self>,
        _: InvokeParams,
        mut results: InvokeResults,
    ) -> Result<(), capnp::Error> {
        refuse_write!(self, results)
    }

    async fn invoke_if(
        self: Rc<Self>,
        _: InvokeIfParams,
        mut results: InvokeIfResults,
    ) -> Result<(), capnp::Error> {
        refuse_write!(self, results)
    }

    async fn revert(
        self: Rc<Self>,
        _: RevertParams,
        mut results: RevertResults,
    ) -> Result<(), capnp::Error> {
        refuse_write!(self, results)
    }

    async fn changes(
        self: Rc<Self>,
        _: ChangesParams,
        _: ChangesResults,
    ) -> Result<(), capnp::Error> {
        Err(self.refused())
    }

    async fn introduce(
        self: Rc<Self>,
        _: IntroduceParams,
        _: IntroduceResults,
    ) -> Result<(), capnp::Error> {
        Err(self.refused())
    }

    async fn watch(self: Rc<Self>, _: WatchParams, _: WatchResults) -> Result<(), capnp::Error> {
        Err(self.refused())
    }
}
