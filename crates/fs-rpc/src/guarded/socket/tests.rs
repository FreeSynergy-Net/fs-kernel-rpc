//! The rows of the socket link, the same asks over the linked reader and over a real socket, and its own rules.
//!
//! Pattern: Test double in the Template Method of the rows (`rows` asked of two routers).

use std::rc::Rc;

use fs_kernel_interfaces::object::{Command, ConditionSpec, Dispatch, Keyed as _, Router};

use super::neighbours::socket_neighbours;
use super::pairs::Pairs;
use super::reads_at::ReadsAt;
use super::test_shelf::{OFFER, Served, door};
use super::test_support::{LIST, ask, catalog_reads, kinds, linked_to, name, query, run, socket};
use crate::Readable as _;
use crate::typed_support::{key, kind};
use fs_kernel_way::Caller;

/// The same router as the linked root makes it.
fn in_process() -> Router {
    let door = door(true);
    let reader = door.reader_for(
        &name("packages"),
        &kinds(&[OFFER]),
        &Caller::made_up("1000", None),
    );
    let mut router = Router::new();
    router.add(Box::new(reader)).expect("one link");
    router
}

async fn page_of(link: &dyn Dispatch) -> Result<Vec<String>, String> {
    link.page(&kind(OFFER), query())
        .await
        .map(|p| p.records.into_iter().map(|r| r.id).collect())
        .map_err(|no| no.kind().key().to_owned())
}

/// Every answer a reader can get, as text: the two links must give the same.
async fn rows(link: &dyn Dispatch) -> Vec<String> {
    let word =
        |no: fs_kernel_interfaces::module::Refusal| format!("{} {}", no.kind().key(), no.detail());
    let mut out = Vec::new();
    let page = link.page(&kind(OFFER), query()).await.map_err(word);
    out.push(format!("page {page:?}"));
    let tree = link.tree(ask("root")).await.map_err(word);
    out.push(format!("tree {tree:?}"));
    let nothing = link.tree(ask("nowhere")).await.map_err(word);
    out.push(format!("unknown {nothing:?}"));
    let filtered = query().only(ConditionSpec::default());
    let filtered = link.page(&kind(OFFER), filtered).await.map_err(word);
    out.push(format!("where {filtered:?}"));
    let other = link.page(&kind("Extra"), query()).await.map_err(word);
    out.push(format!("foreign page {other:?}"));
    let mut foreign = ask("root");
    foreign.kind = kind("Extra");
    let other = link.tree(foreign).await.map_err(word);
    out.push(format!("foreign tree {other:?}"));
    let sent = link
        .send(Command::new(kind(OFFER), "Create", &key("offer.take")))
        .await
        .map_err(word);
    out.push(format!("send {sent:?}"));
    out
}

#[test]
fn the_same_rows_over_the_linked_reader_and_over_the_socket() {
    let (_dir, path) = socket();
    let neighbour = Served::at(&path, || door(true));
    run(async {
        let near = rows(&in_process()).await;
        let (router, lines) = linked_to(&path, LIST);
        assert!(lines.borrow().is_empty(), "nothing is dialled at the start");
        let far = rows(&router).await;
        assert_eq!(near, far);
        assert!(
            far[0].contains("root") && far[0].contains("leaf"),
            "{}",
            far[0]
        );
        assert!(
            !far[0].contains("offer.take"),
            "a read link lists no command"
        );
        assert!(
            far[1].contains("leaf") && !far[1].contains("title"),
            "{}",
            far[1]
        );
        assert!(far[6].contains("read-only"), "{}", far[6]);
        assert_eq!(lines.borrow().len(), 1, "one line, at the first dial");
        assert!(lines.borrow()[0].contains("person's seat"));
    });
    neighbour.stop();
}

#[test]
fn a_kind_not_declared_is_not_read_even_when_the_pair_lists_it() {
    let (_dir, path) = socket();
    run(async {
        let pairs = Pairs::parse(LIST).expect("the list reads");
        let listed = pairs
            .kinds(&name("packages"), &name("catalog"))
            .expect("listed");
        assert!(listed.holds(&kind("Extra")));
        let (router, _) = linked_to(&path, LIST);
        let no = router
            .page(&kind("Extra"), query())
            .await
            .expect_err("no link serves it");
        assert!(no.detail().contains("Extra"), "{}", no.detail());
        let link = super::link::SocketLink::new(
            &name("packages"),
            &name("catalog"),
            kinds(&[OFFER]),
            Some(crate::way::test_at(&path)),
            std::time::Duration::from_secs(5),
            Rc::new(|_: &str| {}),
        );
        let no = link
            .page(&kind("Extra"), query())
            .await
            .expect_err("foreign");
        assert_eq!(no.detail(), "not-read");
        let mut foreign = ask("root");
        foreign.kind = kind("Extra");
        assert_eq!(
            link.tree(foreign).await.expect_err("foreign").detail(),
            "not-read"
        );
        assert_eq!(link.key(), "catalog");
    });
}

#[test]
fn a_page_that_does_not_say_its_type_is_not_taken() {
    let (_dir, path) = socket();
    let neighbour = Served::at(&path, || door(false));
    run(async {
        let (router, _) = linked_to(&path, LIST);
        assert_eq!(page_of(&router).await, Err("unknown-form".to_owned()));
    });
    neighbour.stop();
}

#[test]
fn every_pair_that_is_not_listed_is_refused() {
    let shipped = |reader: &str, neighbour: &str| {
        socket_neighbours(
            &name(reader),
            &[ReadsAt::new(name(neighbour), kinds(&[OFFER]))],
            |_| None,
            |_| panic!("nothing is dialled here"),
        )
    };
    assert!(shipped("packages", "catalog").is_ok());
    for (reader, neighbour) in [
        ("packages", "person"),
        ("group", "person"),
        ("group", "catalog"),
        ("catalog", "packages"),
        ("catalog", "catalog"),
        ("packages", "packages"),
    ] {
        let no = shipped(reader, neighbour).expect_err("not listed");
        assert_eq!(
            no.kind(),
            std::io::ErrorKind::PermissionDenied,
            "{reader} {neighbour}"
        );
    }
}

#[test]
fn the_shipped_row_reads_the_offers_and_no_more() {
    let pairs = Pairs::shipped().expect("the shipped list reads");
    let listed = pairs
        .kinds(&name("packages"), &name("catalog"))
        .expect("the row");
    assert_eq!(*listed, kinds(&[OFFER]));
    assert!(pairs.answer().as_millis() > 0);
    for bad in [
        "",
        "answer_ms = 0",
        "answer_ms = 1\n[[pair]]\nreader = \"a\"",
    ] {
        assert!(Pairs::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn without_a_place_nothing_is_reached_and_nothing_declared_is_no_link() {
    run(async {
        let none = socket_neighbours(&name("packages"), &[], |_| panic!("no place"), |_| {})
            .expect("empty");
        assert!(none.page(&kind(OFFER), query()).await.is_err());
        let lost = socket_neighbours(&name("packages"), &catalog_reads(), |_| None, |_| {})
            .expect("a router");
        let no = lost.tree(ask("root")).await.expect_err("no socket");
        assert_eq!(no.kind().key(), "unavailable");
    });
}
