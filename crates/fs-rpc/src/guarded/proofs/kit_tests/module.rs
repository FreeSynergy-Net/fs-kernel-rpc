//! The module the kit runs against: three records, one of them (`secret`) shown to nobody.
//!
//! Pattern: Test Spy - page reader and rules log their name (the door steps), `apply` keeps what it was handed.

#![allow(clippy::result_large_err, clippy::unused_async_trait_impl)]
#![allow(clippy::unnecessary_literal_bound)]

use fs_interfaces::module::kinds;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use fs_interfaces::decision::{Decide, Ruling};
use fs_interfaces::module::{
    Allowed, Applied, Ask, Blob, ChangeFeed, ChangePage, ChangesQuery, ClearedRevert, Context,
    Declaration, Denied, HiddenReason, ModuleCore, ModuleRead, Page, PageQuery, RecordView,
    Refusal, RightsRules, StepRef, Verdict,
};
use fs_interfaces::object::{Command, Stamped};
use fs_types::Utc;

/// The yes of the rules.
fn yes() -> Verdict {
    Ruling::Yes(Allowed::new())
}

/// The no with `code`.
fn no(code: &str) -> Verdict {
    Ruling::No(Denied::parse(code).expect("a reason code"))
}

pub(super) type Log = Arc<Mutex<Vec<String>>>;

fn log(into: &Log, line: &str) {
    into.lock().expect("log").push(line.to_owned());
}

/// Everyone may do everything, except see the record `secret`.
pub(super) struct Rules(pub(super) Log);

impl<'a> Decide<Ask<'a>> for Rules {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, ask: &Ask<'a>) -> Verdict {
        log(&self.0, &format!("rules:{}", ask.command));
        if ask.record == Some("secret") {
            return no("hidden-record");
        }
        yes()
    }
}

impl RightsRules for Rules {
    fn hidden(&self, _: &Context, _: &str, _: &str) -> Option<HiddenReason> {
        None
    }
}

pub(super) struct Tasks {
    pub(super) rules: Rules,
    pub(super) declared: Declaration,
    pub(super) steps: Log,
    pub(super) got: Rc<RefCell<Vec<Command>>>,
}

impl ModuleRead for Tasks {
    fn level(&self) -> u32 {
        3
    }

    fn provider(&self) -> &str {
        "net.test.Tasks"
    }

    fn rules(&self) -> &dyn RightsRules {
        &self.rules
    }

    fn declared(&self) -> &Declaration {
        &self.declared
    }

    async fn page(&self, _: &Context, query: PageQuery) -> Result<Page, Refusal> {
        log(&self.steps, &format!("page:{}", query.form));
        let mut page = Page::default();
        if ["t1", "t2", "secret"].contains(&query.scope.as_str()) {
            let mut record = RecordView::default();
            record.id = query.scope;
            page.records.push(record);
        }
        Ok(page)
    }

    async fn blob(&self, _: &Context, _: &str, _: &str) -> Result<Blob, Refusal> {
        Err(Refusal::saying(&kinds::UNSUPPORTED, "blob"))
    }

    async fn changes(&self, _: &Context, _: ChangesQuery) -> Result<ChangePage, Refusal> {
        Ok(ChangePage::default())
    }

    fn feed(&self, _: ChangeFeed) {}
}

impl ModuleCore for Tasks {
    /// Keeps what it was handed, as a module with a log or a queue would.
    async fn apply(&self, sent: &Stamped) -> Result<Applied, Refusal> {
        self.got.borrow_mut().push(sent.command().clone());
        Ok(Applied::default())
    }

    async fn command_of(&self, _: &Context, _: &str) -> Result<Option<String>, Refusal> {
        Ok(None)
    }
    async fn revert(&self, _: ClearedRevert<'_>, _: StepRef, _: Utc) -> Result<Applied, Refusal> {
        Err(Refusal::saying(&kinds::UNSUPPORTED, "revert"))
    }
}
