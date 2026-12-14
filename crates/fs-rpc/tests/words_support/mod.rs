//! A module of persons that declares the three read words and writes no code for them.
//!
//! Pattern: Test double (Fake module) + Factory Method (its door).
#![allow(
    dead_code,
    clippy::unused_async_trait_impl,
    clippy::unnecessary_literal_bound,
    clippy::result_large_err // `Refusal` is the contract's own value
)]

use crate::typed_support::{facts, key};
use fs_interfaces::module::kinds;
use std::rc::Rc;

use fs_interfaces::decision::{Decide, Ruling};
use fs_interfaces::module::{
    Actor, Allowed, Applied, Ask, Blob, ChangeFeed, ChangePage, ChangesQuery, ClearedRevert,
    Context, Declaration, Denied, HiddenReason, Invocation, ModuleCore, ModuleRead, Page,
    PageQuery, RecordView, Refusal, RightsRules, StepRef, Value, Verdict,
};
use fs_interfaces::object::{
    Answer, Answering, Bound, Command, Condition, ConditionMaker, Dispatch, Keyed, Link, Makers,
    Registry, Stamped,
};
use fs_interfaces::owner::fake::person;
use fs_rpc::handled::ReadForms;
use fs_rpc::{Caller, Guarded, Ports, READ_COMMAND};
use fs_types::{CheckedName, KindName, PersonRef, Utc};

/// The yes of the rules.
fn yes() -> Verdict {
    Ruling::Yes(Allowed::new())
}

/// The no with `code`.
fn no(code: &str) -> Verdict {
    Ruling::No(Denied::parse(code).expect("a reason code"))
}

const OWNER: &str = "urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e01";
const SECOND: &str = "urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e02";
const LIST: &str = "tiles@1.0.0";
const RECORD: &str = "single-record@1.1.0";
const LEAF: &str = "people.name";

pub fn kind() -> KindName {
    KindName::parse("Person").expect("a kind")
}

/// The second person is not given `struck`, may not `people.get` `locked`, and does not see the name of `grace`.
struct Rules;

impl<'a> Decide<Ask<'a>> for Rules {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, ask: &Ask<'a>) -> Verdict {
        if ask.command == "people.get" {
            RULED.with_borrow_mut(|asked| asked.push(ask.record.unwrap_or_default().to_owned()));
        }
        let second = *ask.who.person() == person(SECOND);
        let struck = ask.command == READ_COMMAND && ask.record == Some("struck");
        let locked = ask.command == "people.get" && ask.record == Some("locked");
        if second && (struck || locked) {
            return no("no-read");
        }
        yes()
    }
}

impl RightsRules for Rules {
    fn hidden(&self, who: &Context, record: &str, field: &str) -> Option<HiddenReason> {
        let second = *who.person() == person(SECOND);
        (second && record == "grace" && field == "name").then_some(HiddenReason::NoRight)
    }
}

fn record(id: &str, name: &str) -> RecordView {
    let mut r = RecordView::default();
    id.clone_into(&mut r.id);
    r.values = vec![Value::new("name", name)];
    r
}

fn records() -> Vec<RecordView> {
    vec![
        record("ada", "Ada"),
        record("grace", "Grace"),
        record("struck", "Stan"),
        record("locked", "Lock"),
    ]
}

pub struct Store {
    declared: Declaration,
    leaves: Registry<dyn ConditionMaker>,
}

impl ModuleRead for Store {
    fn level(&self) -> u32 {
        3
    }
    fn provider(&self) -> &str {
        "test.people"
    }
    fn rules(&self) -> &dyn RightsRules {
        &Rules
    }
    fn declared(&self) -> &Declaration {
        &self.declared
    }
    fn filters(&self, form: &str) -> Option<&Registry<dyn ConditionMaker>> {
        (form == LIST).then_some(&self.leaves)
    }
    async fn page(&self, _: &Context, q: PageQuery) -> Result<Page, Refusal> {
        PAGES.with_borrow_mut(|asked| asked.push(q.scope.clone()));
        TYPES.with_borrow_mut(|asked| {
            asked.push(q.source_type.as_ref().map(|t| t.as_str().to_owned()));
        });
        let mut all = records();
        if q.form == RECORD {
            if q.scope == "stranger" {
                return Err(Refusal::unknown_scope("no such person"));
            }
            // `swapped`: a module that answers another record than the one asked.
            all.retain(|r| r.id == q.scope || (q.scope == "swapped" && r.id == "ada"));
        }
        let mut page = Page::default();
        let limit = if q.limit == 0 { 100 } else { q.limit as usize };
        let from: usize = q.cursor.parse().unwrap_or(0);
        if from + limit < all.len() {
            page.next = (from + limit).to_string();
        }
        page.total = u64::try_from(all.len()).ok();
        page.records = all.into_iter().skip(from).take(limit).collect();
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

impl ModuleCore for Store {
    async fn apply(&self, _: &Stamped) -> Result<Applied, Refusal> {
        panic!("a read word never reaches apply")
    }
    async fn command_of(&self, _: &Context, _: &str) -> Result<Option<String>, Refusal> {
        Ok(None)
    }
    async fn revert(&self, _: ClearedRevert<'_>, _: StepRef, _: Utc) -> Result<Applied, Refusal> {
        Err(Refusal::saying(&kinds::UNSUPPORTED, "read only"))
    }
}

struct NameMaker;

impl Keyed for NameMaker {
    fn key(&self) -> &'static str {
        LEAF
    }
}

impl ConditionMaker for NameMaker {
    fn make(&self, bound: &Bound, _: &dyn Makers) -> Result<Box<dyn Condition>, Refusal> {
        let [text] = bound.args() else {
            return Err(Refusal::saying(&kinds::BAD_ARGUMENTS, "one text"));
        };
        Ok(Box::new(Contains(
            text.text.to_lowercase(),
            bound.fact("about.value.name").map(str::to_lowercase),
        )))
    }
}

struct Contains(String, Option<String>);

impl Condition for Contains {
    fn fulfilled<'a>(&'a self, _: &'a dyn Dispatch, _: Utc) -> Answering<'a> {
        Box::pin(async move {
            match &self.1 {
                None => Answer::Open,
                Some(name) if name.contains(&self.0) => Answer::Yes,
                Some(_) => Answer::No,
            }
        })
    }
}

fn store() -> Store {
    let word = |kind: &str, of: &str, word: &str| {
        facts(&format!("{of}.{word}"), kind, "View").reading(word)
    };
    let declared = Declaration::of(vec![
        word("Person", "people", "get"),
        word("Person", "people", "list"),
        word("Person", "people", "search"),
        word("Pet", "pets", "list"),
    ])
    .expect("a declaration");
    let mut leaves: Registry<dyn ConditionMaker> = Registry::new();
    leaves.register(Box::new(NameMaker)).expect("one maker");
    Store { declared, leaves }
}

pub fn person_of(c: &Caller) -> Option<PersonRef> {
    match c.id() {
        "owner" => Some(person(OWNER)),
        "second" => Some(person(SECOND)),
        _ => None,
    }
}

pub fn ports() -> Ports {
    Ports::new(|_: &Caller| Actor::Person, person_of)
}

/// The door as a maker builds it: ONE line makes the kind readable.
pub fn people(ports: Ports) -> Guarded<Store> {
    let mut forms = ReadForms::new(LIST, RECORD);
    forms.search = Some(LEAF.to_owned());
    Guarded::new(store(), ports).readable("Person", &forms)
}

/// A door whose kind has no search leaf.
pub fn mute(ports: Ports) -> Guarded<Store> {
    Guarded::new(store(), ports).readable("Person", &ReadForms::new(LIST, RECORD))
}

pub fn link(g: &Guarded<Store>, who: &str) -> impl Link + use<> {
    g.linked(g.ports().seat(&Caller::new(who, None), None).map(Rc::new))
}

pub fn asked(key: &str) -> Invocation {
    let mut what = Invocation::default();
    key.clone_into(&mut what.command);
    what
}

pub fn get(id: &str) -> Invocation {
    let mut what = asked("people.get");
    what.record = Some(id.to_owned());
    what
}

pub fn with(mut what: Invocation, args: &[(&str, &str)]) -> Invocation {
    what.args = args.iter().map(|(p, t)| Value::new(p, t)).collect();
    what
}

pub fn command(what: Invocation) -> Command {
    let mut command = Command::new(kind(), "View", &key(&what.command));
    command.what = what;
    command
}

pub async fn send(link: &dyn Dispatch, what: Invocation) -> Result<Applied, Refusal> {
    link.send(command(what)).await
}

thread_local! {
    static PAGES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    static RULED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    static TYPES: std::cell::RefCell<Vec<Option<String>>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The scopes the module was asked a page of since the last call (a test runs on one thread).
pub fn pages_asked() -> Vec<String> {
    PAGES.take()
}

/// The records the rules were asked about `people.get` since the last call.
pub fn rules_asked() -> Vec<String> {
    RULED.take()
}

/// The types the module was asked a page for since the last call (`None` = the ask named none).
pub fn types_asked() -> Vec<Option<String>> {
    TYPES.take()
}
