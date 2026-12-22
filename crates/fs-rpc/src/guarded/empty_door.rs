//! The door of a service whose module is not there yet: no data, no rules, nothing to guard.
//!
//! Pattern: Null Object (a `FormSource` server with no module behind it). Deviation: it is told, live, what to answer
//! (the `OwnerProblem` of the moment), and after the hand-over it says "connect again" on every call.
//! It holds no person, calls nothing and reads no argument beyond what the Cap'n Proto reader needs.

#![allow(clippy::unused_async_trait_impl)] // the generated server trait is async; nothing here awaits

use std::cell::RefCell;
use std::rc::Rc;

use fs_kernel_interfaces::formsource_capnp::form_source::{
    BlobParams, BlobResults, ChangesParams, ChangesResults, HelloParams, HelloResults,
    IntroduceParams, IntroduceResults, InvokeByParams, InvokeByResults, InvokeIfParams,
    InvokeIfResults, InvokeParams, InvokeResults, PageParams, PageResults, RevertParams,
    RevertResults, Server, TreeParams, TreeResults, WatchParams, WatchResults,
};
use fs_kernel_interfaces::module::{Page, Refusal};
use fs_kernel_interfaces::owner::OwnerProblem;
use fs_kernel_types::ProviderName;

use super::wire::{problem_of, refusal_error, write_cursor, write_page};

/// The level an empty door says in `hello`: the first, the one every `FormSource` speaks.
const LEVEL: u32 = 1;

/// What the empty door answers right now. ONE closed set of two, matched only in this file.
enum Said {
    /// The module waits; the problem of the moment decides the answer.
    Waiting(OwnerProblem),
    /// The module's own doors took over: this connection is told to connect again.
    Moved,
}

/// Pattern: Null Object - one `FormSource` capability per connection, all sharing ONE [`Said`]. A clone is the same door.
#[derive(Clone)]
pub(super) struct EmptyDoor {
    provider: ProviderName,
    said: Rc<RefCell<Said>>,
}

impl EmptyDoor {
    /// Waiting, with nothing heard from the owner source yet: everything is refused `unavailable` (fail closed).
    pub(super) fn new(provider: ProviderName) -> Self {
        let unheard = OwnerProblem::Unreachable {
            reason: "the owner source has not answered yet".into(),
        };
        Self {
            provider,
            said: Rc::new(RefCell::new(Said::Waiting(unheard))),
        }
    }

    /// Tell what the owner source answered last; a connection that exists already answers it from its next call.
    pub(super) fn told(&self, problem: OwnerProblem) {
        *self.said.borrow_mut() = Said::Waiting(problem);
    }

    /// The module's own doors took over: every connection of this door says "connect again" from now on.
    pub(super) fn moved(&self) {
        *self.said.borrow_mut() = Said::Moved;
    }

    /// The refusal this call gets, or "connect again" (`Err`) after the hand-over.
    #[allow(clippy::result_large_err)] // not the contract's `Refusal` in an error position: the error is the RPC one
    fn refusal(&self) -> Result<Refusal, capnp::Error> {
        match &*self.said.borrow() {
            Said::Waiting(problem) => Ok(problem.refusal()),
            Said::Moved => Err(again()),
        }
    }

    /// The refusal of a call that has no partial answer, or "connect again".
    fn refuse(&self) -> capnp::Error {
        match self.refusal() {
            Ok(refusal) => refusal_error(&refusal),
            Err(again) => again,
        }
    }

    /// The answer of a write: `failed` + `problem`, as `Conn` writes it; or "connect again".
    fn failed(&self, write: impl FnOnce(&Refusal)) -> Result<(), capnp::Error> {
        write(&self.refusal()?);
        Ok(())
    }
}

fn again() -> capnp::Error {
    capnp::Error::disconnected("handed over: connect again".into())
}

impl Server for EmptyDoor {
    async fn hello(
        self: Rc<Self>,
        _: HelloParams,
        mut results: HelloResults,
    ) -> Result<(), capnp::Error> {
        if let Said::Moved = &*self.said.borrow() {
            return Err(again());
        }
        let mut out = results.get();
        out.set_level(LEVEL);
        out.set_provider(self.provider.to_string());
        Ok(())
    }

    async fn page(
        self: Rc<Self>,
        _: PageParams,
        mut results: PageResults,
    ) -> Result<(), capnp::Error> {
        let page = match &*self.said.borrow() {
            Said::Moved => return Err(again()),
            Said::Waiting(problem) => match problem.notice() {
                Some(notice) => Page::noticed(notice),
                None => return Err(refusal_error(&problem.refusal())),
            },
        };
        let mut out = results.get();
        write_page(out.reborrow().init_page(), &page);
        out.set_type("");
        write_cursor(out.init_next(), "");
        Ok(())
    }

    async fn tree(self: Rc<Self>, _: TreeParams, _: TreeResults) -> Result<(), capnp::Error> {
        Err(self.refuse())
    }

    async fn blob(self: Rc<Self>, _: BlobParams, _: BlobResults) -> Result<(), capnp::Error> {
        Err(self.refuse())
    }

    async fn invoke(
        self: Rc<Self>,
        _: InvokeParams,
        mut results: InvokeResults,
    ) -> Result<(), capnp::Error> {
        self.failed(|why| {
            let mut out = results.get();
            out.set_failed(true);
            problem_of(why).write(out.init_problem());
        })
    }

    async fn invoke_if(
        self: Rc<Self>,
        _: InvokeIfParams,
        mut results: InvokeIfResults,
    ) -> Result<(), capnp::Error> {
        self.failed(|why| {
            let mut out = results.get();
            out.set_failed(true);
            problem_of(why).write(out.init_problem());
        })
    }

    async fn invoke_by(
        self: Rc<Self>,
        _: InvokeByParams,
        mut results: InvokeByResults,
    ) -> Result<(), capnp::Error> {
        self.failed(|why| {
            let mut out = results.get();
            out.set_failed(true);
            problem_of(why).write(out.init_problem());
        })
    }

    async fn revert(
        self: Rc<Self>,
        _: RevertParams,
        mut results: RevertResults,
    ) -> Result<(), capnp::Error> {
        self.failed(|why| {
            let mut out = results.get();
            out.set_failed(true);
            problem_of(why).write(out.init_problem());
        })
    }

    async fn changes(
        self: Rc<Self>,
        _: ChangesParams,
        _: ChangesResults,
    ) -> Result<(), capnp::Error> {
        Err(self.refuse())
    }

    async fn introduce(
        self: Rc<Self>,
        _: IntroduceParams,
        _: IntroduceResults,
    ) -> Result<(), capnp::Error> {
        Err(self.refuse())
    }

    async fn watch(self: Rc<Self>, _: WatchParams, _: WatchResults) -> Result<(), capnp::Error> {
        Err(self.refuse())
    }
}
