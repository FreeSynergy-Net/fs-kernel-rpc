//! The read link of a neighbour (CO-2, CO-3): published records only, read only, as a bot.
//!
//! Pattern: Scenario test over the Protection Proxy.
#![allow(clippy::result_large_err, clippy::wildcard_imports)] // `Refusal` is the contract's own value

mod guarded_support;
mod tree_support;
mod typed_support;

use crate::typed_support::{key, kind, sight};
use fs_interfaces::decision::{Decide, Ruling};
use fs_interfaces::module::{
    Allowed, Ask, Context, Denied, HiddenReason, PageQuery, RightsRules, Verdict,
};
use fs_interfaces::object::Keyed as _;
use fs_interfaces::object::{Command, Dispatch, Link, PROVABLE, ProofAsk};
use fs_interfaces::owner::fake::person;
use fs_kernel_rights::{KindSet, OwnerOnly, PublishedRead};
use fs_rpc::{Caller, Guarded, NeighbourRead, NoPermits, Ports, ProviderName, Reader};
use fs_types::CheckedName;
use fs_types::KindName;
use guarded_support::client::run;
use tree_support::*;

/// The yes of the rules.
fn yes() -> Verdict {
    Ruling::Yes(Allowed::new())
}

/// The no with `code`.
fn no(code: &str) -> Verdict {
    Ruling::No(Denied::parse(code).expect("a reason code"))
}

fn publisher(ports: Ports) -> Guarded<Store> {
    let offers = KindSet::of([kind(OFFER)]);
    let rules = PublishedRead::new(offers.clone(), Kinds, OwnerOnly::new(person(OWNER)));
    guarded(rules, ports).publishes(offers, Kinds)
}

fn reader(g: &Guarded<Store>, reads: &[&str]) -> Reader {
    let reads = KindSet::of(reads.iter().map(|k| kind(k)));
    let holder = ProviderName::parse("test.packages").expect("a provider");
    g.reader(&holder, &reads, &Caller::new("owner", None))
}

#[test]
fn a_neighbour_reads_published_records_and_does_nothing_else() {
    run(async {
        let g = publisher(ports().with_permits(NeighbourRead(NoPermits)));
        let neighbour = reader(&g, &[OFFER, SOURCE]);
        // Only what is published AND read is routed.
        assert_eq!(neighbour.kinds(), [kind(OFFER)]);
        let page = neighbour.page(&kind(OFFER), PageQuery::default()).await;
        let page = page.expect("offers are published");
        assert!(page.records.iter().any(|r| r.id == "root"));
        assert!(page.records.iter().all(|r| !r.id.starts_with("source")));
        assert!(neighbour.tree(ask("root", 2)).await.is_ok());
        assert_eq!(refusal(&neighbour, ask("source-1", 0)).await, "not-found");
        let source = neighbour.page(&kind(SOURCE), PageQuery::default()).await;
        assert_eq!(
            source.err().map(|no| no.detail().to_owned()).as_deref(),
            Some("not-read")
        );
        let sent = neighbour
            .send(Command::new(kind(OFFER), "Create", &key("offer.add")))
            .await;
        assert_eq!(
            sent.err().map(|no| no.detail().to_owned()).as_deref(),
            Some("read-only")
        );
        let sight = sight(OFFER, "root", PROVABLE[0]);
        let ask = ProofAsk::new(sight, "test.packages");
        let proof = neighbour.prove(ask).await;
        assert_eq!(
            proof.err().map(|no| no.detail().to_owned()).as_deref(),
            Some("read-only")
        );
    });
}

#[test]
fn a_read_link_without_the_shipped_profile_reads_nothing() {
    run(async {
        let g = publisher(ports());
        let page = reader(&g, &[OFFER])
            .page(&kind(OFFER), PageQuery::default())
            .await;
        assert_eq!(
            page.err().map(|no| no.kind().key().to_owned()).as_deref(),
            Some("forbidden")
        );
    });
}

/// Pattern: Test double - rules that refuse nobody anything.
struct AllowAll;

impl<'a> Decide<Ask<'a>> for AllowAll {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, _: &Ask<'a>) -> Verdict {
        yes()
    }
}

impl RightsRules for AllowAll {
    fn hidden(&self, _: &Context, _: &str, _: &str) -> Option<HiddenReason> {
        None
    }
}

/// Pattern: Test double - rules that go by the person alone: the owner sees everything, anybody else nothing.
struct OwnerByPerson;

impl<'a> Decide<Ask<'a>> for OwnerByPerson {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, ask: &Ask<'a>) -> Verdict {
        if *ask.who.person() == person(OWNER) {
            yes()
        } else {
            no("not-the-owner")
        }
    }
}

impl RightsRules for OwnerByPerson {
    fn hidden(&self, who: &Context, _: &str, _: &str) -> Option<HiddenReason> {
        (*who.person() != person(OWNER)).then_some(HiddenReason::NoRight)
    }
}

fn open_to(rules: impl RightsRules + 'static) -> Guarded<Store> {
    let offers = KindSet::of([kind(OFFER)]);
    guarded(rules, ports().with_permits(NeighbourRead(NoPermits))).publishes(offers, Kinds)
}

/// M1: the door holds the link to the published kinds, whatever the rules, the label and the form say.
#[test]
fn the_door_bounds_the_link_even_with_rules_that_allow_everything() {
    run(async {
        let g = open_to(AllowAll);
        let neighbour = reader(&g, &[OFFER, SOURCE]);
        for form in [FORM, "source@1.0.0", ""] {
            let mut query = PageQuery::default();
            query.form = form.to_owned();
            let page = neighbour.page(&kind(OFFER), query).await.expect("a page");
            assert!(page.records.iter().any(|r| r.id == "root"), "{form}");
            assert!(page.records.iter().all(|r| !r.id.starts_with("source")));
            assert!(page.may.is_empty() && page.records.iter().all(|r| r.may.is_empty()));
            assert_eq!(page.total, None);
        }
        assert_eq!(refusal(&neighbour, ask("source-1", 0)).await, "not-found");
        // The program's own link of the same door is not narrowed.
        let own = link(&g, "owner")
            .page(&kind(SOURCE), PageQuery::default())
            .await;
        assert!(
            own.expect("a page")
                .records
                .iter()
                .any(|r| r.id == "source-1")
        );
        // A holder that reads another kind gets no offer either.
        assert_eq!(reader(&g, &[SOURCE]).kinds(), [] as [KindName; 0]);
    });
}

/// M2: the neighbour's seat is nobody, so rules by person give it nothing of the owner's view.
#[test]
fn rules_by_person_give_the_neighbour_nothing_of_the_owner() {
    run(async {
        let g = open_to(OwnerByPerson);
        let neighbour = reader(&g, &[OFFER]);
        let page = neighbour.page(&kind(OFFER), PageQuery::default()).await;
        assert!(page.is_ok_and(|p| p.records.is_empty()));
        assert_eq!(refusal(&neighbour, ask("root", 1)).await, "not-found");
    });
}
