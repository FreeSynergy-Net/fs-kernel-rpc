//! `FormSource.page` carries the `type` of the asker to the module and writes the echo of the entry that answered.
//!
//! Pattern: Test (in-process). Mutant: without `source_type` read in `conn.rs` the typed ask of a wrong type is answered
//! (not `unknown-form`); without `set_type` the echo is empty. An ask without a type is answered as before.

mod guarded_support;

use fs_rpc::Problem;
use guarded_support::client::*;

async fn ask(c: &fs_interfaces::formsource_capnp::form_source::Client, ty: &str) -> Result<(String, usize), Problem> {
    let mut req = c.page_request();
    req.get().set_form("notes@1.0.0");
    req.get().set_type(ty);
    match req.send().promise.await {
        Ok(r) => {
            let r = r.get().unwrap();
            let n = r.get_page().unwrap().get_records().unwrap().len() as usize;
            Ok((r.get_type().unwrap().to_string().unwrap(), n))
        }
        Err(e) => Err(Problem::from_error(&e).expect("a problem")),
    }
}

#[test]
fn typed_ask_is_echoed_wrong_type_is_unknown_form_untyped_is_unchanged() {
    run(async {
        let (mut g, _) = notes();
        let c = connect(&mut g, "alice");
        invoke(&c, guarded_support::CREATE, "", &[("text", "one"), ("secret", "s")]).await;
        assert_eq!(ask(&c, "Note").await.unwrap(), ("Note".to_owned(), 1), "typed: echo");
        assert_eq!(
            ask(&c, "Other").await.unwrap_err().status,
            404,
            "another type: unknown-form"
        );
        // Untyped: the same records as before the field existed.
        assert_eq!(ask(&c, "").await.unwrap().1, 1, "untyped: unchanged answer");
        assert_eq!(ids_of(&c).await, 1, "plain page helper unchanged");
    });
}

async fn ids_of(c: &fs_interfaces::formsource_capnp::form_source::Client) -> usize {
    page(c).await.get().unwrap().get_page().unwrap().get_records().unwrap().len() as usize
}
