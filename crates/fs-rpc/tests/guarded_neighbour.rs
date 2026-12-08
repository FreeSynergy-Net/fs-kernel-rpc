//! The read link of a neighbour (CO-2, CO-3): published records only, read only, as a bot.
//!
//! Pattern: Scenario test over the Protection Proxy.
#![allow(clippy::result_large_err, clippy::wildcard_imports)] // `Refusal` is the contract's own value

mod guarded_support;
mod tree_support;

use fs_interfaces::module::PageQuery;
use fs_interfaces::object::{Command, Dispatch, Link, PROVABLE, ProofAsk, Sight};
use fs_interfaces::owner::fake::person;
use fs_kernel_rights::{KindSet, OwnerOnly, PublishedRead};
use fs_rpc::{Caller, Guarded, NeighbourRead, NoPermits, Ports, Reader};
use guarded_support::client::run;
use tree_support::*;

fn publisher(ports: Ports) -> Guarded<Store> {
    let offers = KindSet::of([kind(OFFER)]);
    let rules = PublishedRead::new(offers.clone(), Kinds, OwnerOnly::new(person(OWNER)));
    guarded(rules, ports).publishes(offers)
}

fn reader(g: &Guarded<Store>, reads: &[&str]) -> Reader {
    let reads = KindSet::of(reads.iter().map(|k| kind(k)));
    g.reader("test.packages", &reads, &Caller::new("owner", None))
}

#[test]
fn a_neighbour_reads_published_records_and_does_nothing_else() {
    run(async {
        let g = publisher(ports().with_permits(NeighbourRead(NoPermits)));
        let neighbour = reader(&g, &[OFFER, SOURCE]);
        // Only what is published AND read is routed.
        assert_eq!(neighbour.kinds(), [OFFER]);
        let page = neighbour.page(OFFER, PageQuery::default()).await;
        let page = page.expect("offers are published");
        assert!(page.records.iter().any(|r| r.id == "root"));
        assert!(page.records.iter().all(|r| !r.id.starts_with("source")));
        assert!(neighbour.tree(ask("root", 2)).await.is_ok());
        assert_eq!(refusal(&neighbour, ask("source-1", 0)).await, "not-found");
        let source = neighbour.page(SOURCE, PageQuery::default()).await;
        assert_eq!(
            source.err().map(|no| no.detail).as_deref(),
            Some("not-read")
        );
        let sent = neighbour
            .send(Command::new(OFFER, "Create", "offer.add"))
            .await;
        assert_eq!(sent.err().map(|no| no.detail).as_deref(), Some("read-only"));
        let sight = Sight::new(OFFER, "root", PROVABLE[0]).expect("a sight");
        let ask = ProofAsk::new(sight, "test.packages");
        let proof = neighbour.prove(ask).await;
        assert_eq!(
            proof.err().map(|no| no.detail).as_deref(),
            Some("read-only")
        );
    });
}

#[test]
fn a_read_link_without_the_shipped_profile_reads_nothing() {
    run(async {
        let g = publisher(ports());
        let page = reader(&g, &[OFFER]).page(OFFER, PageQuery::default()).await;
        assert_eq!(page.err().map(|no| no.kind).as_deref(), Some("forbidden"));
    });
}
