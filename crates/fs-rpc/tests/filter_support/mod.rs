//! A shelf of records for the filter in the door: `secret` is hidden from the second asker, one record is struck for them.
//!
//! Pattern: Test double (Fake module + Spy) + Factory Method (its filter leaf makers).
#![allow(
    dead_code,
    clippy::field_reassign_with_default,
    clippy::unused_async_trait_impl,
    clippy::unnecessary_literal_bound,
    clippy::result_large_err // `Refusal` is the contract's own value
)]

use crate::typed_support::{facts, kind};
use crate::typed_support::{no, yes};
use fs_kernel_interfaces::module::kinds;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use capnp::capability::FromClientHook;
use fs_kernel_interfaces::decision::Decide;
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::{
    Actor, Allowed, Applied, Ask, Blob, ChangeFeed, ChangePage, ChangesQuery, ClearedRevert,
    Context, Declaration, Denied, HiddenReason, ModuleCore, ModuleRead, Page, PageQuery,
    RecordView, Refusal, RightsRules, StepRef, Value, Verdict,
};
use fs_kernel_interfaces::object::{
    ABOUT_KIND, ABOUT_RECORD, Answer, Answering as Answered, Bound, Condition, ConditionMaker,
    ConditionSpec, Dispatch, Keyed, Makers, Registry, Stamped,
};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_types::Utc;
use fs_kernel_way::Caller;
use fs_rpc::{Guarded, PerConnection, Ports, READ_COMMAND};

pub const OWNER: &str = "urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e01";
pub const SECOND: &str = "urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e02";
/// The filterable form.
pub const SHELF: &str = "shelf@1.0.0";
/// A form without filter makers.
pub const PLAIN: &str = "plain@1.0.0";
/// The record the second asker may not see at all.
pub const STRUCK: &str = "r0001";
/// More than one call examines (`WHERE_MAX_EXAMINED`), fewer than the page walk of the conformance kit allows.
pub const RECORDS: usize = 800;

/// Shared with the makers, which are `Send + Sync`.
pub type Facts = Arc<Mutex<Vec<Vec<String>>>>;

/// What the module saw.
#[derive(Default)]
pub struct Seen {
    pub pages: Cell<usize>,
    /// The page limit the module was handed last.
    pub limit: Cell<u32>,
    /// A `where` reached `ModuleRead::page`.
    pub handed: Cell<bool>,
    /// The names of the `about.` facts every leaf was built with.
    pub facts: Facts,
}

/// One filter leaf of the shelf.
#[derive(Clone, Copy)]
enum What {
    /// `field` = `value`, read from `about.value.<field>`; no fact: `Open`.
    Is,
    /// `Yes` for every record the leaf is told about.
    Known,
    /// Needs `about.kind`; no fact: `Open`.
    KindIs,
    /// `Yes` if the bus lets it read anything.
    Peeks,
}

struct Maker(&'static str, What, Facts);

impl Keyed for Maker {
    fn key(&self) -> &str {
        self.0
    }
}

struct Built(What, Bound);

/// A stored argument, or a fact the leaf is asked about (`about.`; a stored argument never has such a name).
fn arg<'a>(bound: &'a Bound, path: &str) -> Option<&'a str> {
    let stored = bound.args().iter().find(|a| a.path == path);
    stored.map(|a| a.text.as_str()).or_else(|| bound.fact(path))
}

impl ConditionMaker for Maker {
    fn make(&self, bound: &Bound, _: &dyn Makers) -> Result<Box<dyn Condition>, Refusal> {
        let takes: &[&str] = match self.1 {
            What::Is => &["field", "value"],
            _ => &[],
        };
        let own: Vec<&str> = bound.args().iter().map(|a| a.path.as_str()).collect();
        let once = own
            .iter()
            .all(|p| own.iter().filter(|o| *o == p).count() == 1);
        if !bound.parts().is_empty() || !once || !own.iter().all(|p| takes.contains(p)) {
            return Err(Refusal::saying(&kinds::BAD_ARGUMENTS, "not mine"));
        }
        self.2
            .lock()
            .expect("facts")
            .push(bound.facts().iter().map(|a| a.path.clone()).collect());
        Ok(Box::new(Built(self.1, bound.clone())))
    }
}

impl Condition for Built {
    fn fulfilled<'a>(&'a self, bus: &'a dyn Dispatch, _: Utc) -> Answered<'a> {
        Box::pin(async move {
            let spec = &self.1;
            let yes = |b: bool| if b { Answer::Yes } else { Answer::No };
            match self.0 {
                What::Is => {
                    let field = arg(spec, "field").unwrap_or_default();
                    arg(spec, &format!("about.value.{field}"))
                        .map_or(Answer::Open, |v| yes(Some(v) == arg(spec, "value")))
                }
                What::Known => arg(spec, ABOUT_RECORD).map_or(Answer::Open, |_| Answer::Yes),
                What::KindIs => arg(spec, ABOUT_KIND).map_or(Answer::Open, |_| Answer::Yes),
                What::Peeks => yes(bus.page(&kind("Item"), PageQuery::default()).await.is_ok()),
            }
        })
    }
}

struct Rules;

impl<'a> Decide<Ask<'a>> for Rules {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, ask: &Ask<'a>) -> Verdict {
        let second = *ask.who.person() == person(SECOND);
        // A bot (an AI seat) is shown less than the person it stands for: the same record is struck for it.
        let bot = !matches!(ask.who.actor(), Actor::Person);
        if (second || bot) && ask.command == READ_COMMAND && ask.record == Some(STRUCK) {
            return no("no-read");
        }
        yes()
    }
}

impl RightsRules for Rules {
    fn hidden(&self, who: &Context, _: &str, field: &str) -> Option<HiddenReason> {
        let bot = !matches!(who.actor(), Actor::Person);
        (field == "secret" && (bot || *who.person() == person(SECOND)))
            .then_some(HiddenReason::NoRight)
    }
}

pub struct Shelf {
    pub seen: Rc<Seen>,
    makers: Registry<dyn ConditionMaker>,
    declared: Declaration,
}

impl Shelf {
    pub fn new() -> Self {
        Self::claiming(&[])
    }

    /// A shelf whose filter registry also holds a leaf under each of `keys`.
    pub fn claiming(keys: &[&'static str]) -> Self {
        let seen = Rc::new(Seen::default());
        let mut makers = Registry::<dyn ConditionMaker>::new();
        let own = [
            ("is", What::Is),
            ("known", What::Known),
            ("kind-is", What::KindIs),
            ("peeks", What::Peeks),
        ];
        for (key, what) in own
            .into_iter()
            .chain(keys.iter().map(|k| (*k, What::Known)))
        {
            makers
                .register(Box::new(Maker(key, what, seen.facts.clone())))
                .expect("a leaf");
        }
        Self {
            seen,
            makers,
            // The one read word of the kind `Item`: an AI seat reads the shelf only through it.
            declared: Declaration::of(vec![facts("shelf.list", "Item", "View").reading("list")])
                .expect("a declaration"),
        }
    }
}

/// Record `n`: `title` is `t<n>` (`far` for three at the end), `secret` is `s<n>`, `tag` stands twice on `r0002`.
fn record(n: usize) -> RecordView {
    let mut r = RecordView::default();
    r.id = format!("r{n:04}");
    let title = if (700..703).contains(&n) {
        "far".to_owned()
    } else {
        format!("t{n}")
    };
    r.values = vec![
        Value::new("title", &title),
        Value::new("secret", &format!("s{n}")),
    ];
    if n == 2 {
        r.values.push(Value::new("tag", "a"));
        r.values.push(Value::new("tag", "b"));
    }
    r
}

impl ModuleRead for Shelf {
    fn level(&self) -> u32 {
        3
    }
    fn provider(&self) -> &str {
        "test.shelf"
    }
    fn rules(&self) -> &dyn RightsRules {
        &Rules
    }
    fn declared(&self) -> &Declaration {
        &self.declared
    }
    fn filters(&self, form: &str) -> Option<&Registry<dyn ConditionMaker>> {
        (form == SHELF).then_some(&self.makers)
    }
    async fn page(&self, _: &Context, q: PageQuery) -> Result<Page, Refusal> {
        self.seen.pages.set(self.seen.pages.get() + 1);
        self.seen.limit.set(q.limit);
        if q.filter.is_some() {
            self.seen.handed.set(true);
        }
        let size = if q.limit == 0 { 100 } else { q.limit as usize };
        let from: usize = q.cursor.parse().unwrap_or(0).min(RECORDS);
        let to = from.saturating_add(size).min(RECORDS);
        let mut page = Page::default();
        page.records = (from..to).map(record).collect();
        page.total = Some(RECORDS as u64);
        if to < RECORDS {
            page.next = to.to_string();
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

/// The owner and the second asker of one real `Guarded` around `shelf`.
pub fn open(shelf: Shelf) -> (Rc<Seen>, form_source::Client, form_source::Client) {
    let seen = shelf.seen.clone();
    let ports = Ports::new(
        |_: &Caller| Actor::Person,
        |c: &Caller| Some(person(if c.id() == "owner" { OWNER } else { SECOND })),
    );
    let mut g = Guarded::new(shelf, ports);
    let mut connect = |who: &str| -> form_source::Client {
        FromClientHook::new(g.bootstrap(&Caller::made_up(who, None)).hook)
    };
    let (owner, second) = (connect("owner"), connect("second"));
    (seen, owner, second)
}

pub fn leaf(kind: &str) -> ConditionSpec {
    let mut s = ConditionSpec::default();
    s.kind = kind.into();
    s
}

pub fn is(field: &str, value: &str) -> ConditionSpec {
    let mut s = leaf("is");
    s.args = vec![Value::new("field", field), Value::new("value", value)];
    s
}

pub fn join(kind: &str, parts: Vec<ConditionSpec>) -> ConditionSpec {
    let mut s = leaf(kind);
    s.parts = parts;
    s
}
