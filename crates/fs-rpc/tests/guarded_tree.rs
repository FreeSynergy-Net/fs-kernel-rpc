//! `tree` served by the door (TS-2): rows TC1-TC6 over the wire, the same asks over the linked link.
//!
//! Pattern: Test double in the Template Method of the conformance kit.
#![allow(clippy::result_large_err, clippy::wildcard_imports)] // `Refusal` is the contract's own value

mod guarded_support;
mod tree_support;
mod typed_support;

use capnp::capability::FromClientHook;
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::Value;
use fs_kernel_interfaces::object::{Disclosure, Dispatch};
use fs_kernel_module::conformance::run_conformance;
use fs_kernel_module::{DeclaredCommand, DeclaredForm, FormSourceFixture, Sample, TreeCase};
use fs_kernel_way::Caller;
use fs_rpc::PerConnection;
use guarded_support::client::run;
use guarded_support::starting;
use tree_support::*;

#[test]
fn a_tree_holds_only_what_the_page_gives_and_what_was_asked() {
    run(async {
        let g = guarded(Rules, ports());
        let (owner, second) = (link(&g, "owner"), link(&g, "second"));
        let all = owner.tree(ask("root", 3)).await.expect("a tree");
        assert_eq!(ids(&all), ["struck", "loose"]);
        // A struck record is absent; a hidden parent field is no edge.
        let cut = second.tree(ask("root", 3)).await.expect("a tree");
        assert!(ids(&cut).is_empty() && cut.more.is_empty());
        // Not allowed and not there answer the same.
        assert_eq!(refusal(&second, ask("struck", 0)).await, "not-found");
        assert_eq!(refusal(&second, ask("nowhere", 0)).await, "not-found");
        let mut narrow = ask("root", 1);
        narrow.asked = Disclosure::only(["name"]);
        let named = owner.tree(narrow).await.expect("a tree");
        assert_eq!(named.values, [Value::new("name", "root")]);
        assert_eq!(named.children[0].values.len(), 1);
        // A form without a parent relation: the root alone.
        let mut flat = ask("root", 3);
        flat.form = "plain@1.0.0".to_owned();
        assert_eq!(owner.tree(flat).await.expect("a tree").children, []);
    });
}

#[test]
fn a_repeat_is_a_reference_and_a_wide_node_says_more() {
    run(async {
        let g = guarded(Rules, ports());
        let owner = link(&g, "owner");
        let ring = owner.tree(ask("ring", u32::MAX)).await.expect("a tree");
        let again = &ring.children[0].children[0];
        assert_eq!(again.id, "ring");
        assert!(again.values.is_empty() && again.children.is_empty());
        // Linked: going on, and the cursor is bound to asker and ask.
        let first = owner.tree(ask("wide", 1)).await.expect("a tree");
        assert!(first.children.len() < WIDE && !first.more.is_empty());
        let mut on = ask("wide", 1);
        on.after.clone_from(&first.more);
        let next = owner.tree(on.clone()).await.expect("the rest");
        assert_eq!(first.children.len() + next.children.len(), WIDE);
        let second = link(&g, "second");
        assert_eq!(refusal(&second, on.clone()).await, "bad-arguments");
        let mut other = on.clone();
        other.root = "root".to_owned();
        assert_eq!(refusal(&owner, other).await, "bad-arguments");
        on.asked = Disclosure::default();
        assert_eq!(refusal(&owner, on).await, "bad-arguments");
    });
}

struct Case(form_source::Client, TreeCase);

impl FormSourceFixture for Case {
    fn client(&self) -> form_source::Client {
        self.0.clone()
    }
    fn level(&self) -> u32 {
        3
    }
    fn forms(&self) -> Vec<DeclaredForm> {
        Vec::new()
    }
    fn commands(&self) -> Vec<DeclaredCommand> {
        Vec::new()
    }
    fn samples(&self) -> Vec<Sample> {
        Vec::new()
    }
    fn tree(&self) -> Option<TreeCase> {
        Some(self.1.clone())
    }
}

#[test]
fn the_kit_rows_tc1_to_tc6_pass_over_the_wire() {
    run(async {
        let mut g = guarded(Rules, ports());
        let mut connect = |who: &str| -> form_source::Client {
            FromClientHook::new(g.bootstrap(&Caller::made_up(who, None)).hook)
        };
        let (owner, second) = (connect("owner"), connect("second"));
        let case = TreeCase::new(FORM, OFFER, "wide", "root", second);
        let report = run_conformance(&Case(owner, case)).await;
        assert!(
            starting(report.failures(), "TC").is_empty(),
            "{:?}",
            report.failures()
        );
        assert!(
            starting(report.skipped(), "TC").is_empty(),
            "{:?}",
            report.skipped()
        );
    });
}
