//! The scopes of the settings module: its own program (and none) is followed, any other is unknown.
//!
//! Pattern: none (tests).

mod module_support;

use fs_kernel_interfaces::formsource_capnp::{change_sink, form_source};
use fs_rpc::Guarded;
use fs_settings::MemoryStore;
use module_support::{FORM, connect, core, ports, run};

struct Silent;

impl change_sink::Server for Silent {}

async fn follows(c: &form_source::Client, scope: &str) -> (Option<String>, Option<String>) {
    let mut req = c.changes_request();
    req.get().set_scope(scope);
    let changes = req.send().promise.await.err().map(|e| e.to_string());
    let mut req = c.watch_request();
    req.get().set_form(FORM);
    req.get().set_scope(scope);
    req.get().set_sink(capnp_rpc::new_client(Silent));
    let watch = req.send().promise.await.err().map(|e| e.to_string());
    (changes, watch)
}

#[test]
fn only_the_own_program_is_a_scope() {
    run(async {
        let mut g = Guarded::new(core(&MemoryStore::default()), ports());
        let c = connect(&mut g, "owner");
        for scope in ["", "tasks"] {
            assert_eq!(follows(&c, scope).await, (None, None), "{scope:?}");
        }
        let (changes, watch) = follows(&c, "board").await;
        for err in [changes, watch] {
            let err = err.expect("unknown");
            assert!(err.contains("form-source-unknown-scope"), "{err}");
        }
    });
}
