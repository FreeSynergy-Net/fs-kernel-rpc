//! `FormSource.page` carries the `type` of the asker to the module and writes the echo of the entry that answered.
//!
//! Pattern: Test (in-process). Mutant: without `source_type` read in `conn.rs` the typed ask of a wrong type is answered
//! (not `unknown-form`); without `set_type` the echo is empty. An ask without a type is answered as before.

mod guarded_support;
mod reach_support;
mod typed_support;

use crate::typed_support::kind;
use fs_rpc::Problem;
use guarded_support::client::*;

async fn ask(
    c: &fs_kernel_interfaces::formsource_capnp::form_source::Client,
    ty: &str,
) -> Result<(String, usize), u16> {
    let mut req = c.page_request();
    req.get().set_form("notes@1.0.0");
    req.get().set_type(ty);
    match req.send().promise.await {
        Ok(r) => {
            let r = r.get().unwrap();
            let n = r.get_page().unwrap().get_records().unwrap().len() as usize;
            Ok((r.get_type().unwrap().to_string().unwrap(), n))
        }
        Err(e) => Err(Problem::from_error(&e).expect("a problem").status),
    }
}

#[test]
fn typed_ask_is_echoed_wrong_type_is_unknown_form_untyped_is_unchanged() {
    run(async {
        let (mut g, _) = notes();
        let c = connect(&mut g, "alice");
        invoke(
            &c,
            guarded_support::CREATE,
            "",
            &[("text", "one"), ("secret", "s")],
        )
        .await;
        assert_eq!(
            ask(&c, "Note").await.unwrap(),
            ("Note".to_owned(), 1),
            "typed: echo"
        );
        assert_eq!(
            ask(&c, "Other").await.unwrap_err(),
            404,
            "another type: unknown-form"
        );
        // Junk is a type like any other on the wire; this module serves none of that name: 404, never another type's records.
        assert_eq!(ask(&c, "no such type").await.unwrap_err(), 404, "junk type");
        // Untyped: the same records as before the field existed.
        assert_eq!(ask(&c, "").await.unwrap().1, 1, "untyped: unchanged answer");
        assert_eq!(ids_of(&c).await, 1, "plain page helper unchanged");
    });
}

async fn ids_of(c: &fs_kernel_interfaces::formsource_capnp::form_source::Client) -> usize {
    page(c)
        .await
        .get()
        .unwrap()
        .get_page()
        .unwrap()
        .get_records()
        .unwrap()
        .len() as usize
}

/// The linked page takes the type from the kind it reads; a type the ask names that differs from the kind is refused.
#[test]
fn a_linked_page_is_typed_by_its_kind_and_refuses_another_named_type() {
    use fs_kernel_interfaces::module::{PageQuery, TargetType};
    use fs_kernel_interfaces::object::Dispatch;
    use fs_kernel_way::Caller;
    run(async {
        let (g, _) = notes();
        let link = g.linked(
            g.ports()
                .seat(&Caller::made_up("alice", None), None)
                .map(std::rc::Rc::new),
        );
        let mut q = PageQuery::default();
        q.form = "notes@1.0.0".into();
        let page = link.page(&kind("Note"), q.clone()).await.unwrap();
        assert_eq!(page.answered.as_str(), "Note", "typed by the kind");
        // The fixture serves only `Note`: a link that reads the kind `Other` must get 404 for an untyped ask (typed by the kind) and
        // for an ask that names `Note` (a named type that differs from the kind).
        let untyped = link.page(&kind("Other"), q.clone()).await.unwrap_err();
        assert_eq!(untyped.status().code(), 404, "untyped ask of another kind");
        let named = q.clone().of_type(TargetType::parse("Note").unwrap());
        let mismatch = link.page(&kind("Other"), named).await.unwrap_err();
        assert_eq!(mismatch.status().code(), 404, "named Note, kind Other");
        let other = q.of_type(TargetType::parse("Other").unwrap());
        let no = link.page(&kind("Note"), other).await.unwrap_err();
        assert_eq!(
            no.status().code(),
            404,
            "a named type that differs from the kind"
        );
    });
}
