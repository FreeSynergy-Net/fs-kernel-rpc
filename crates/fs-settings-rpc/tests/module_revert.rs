//! `revert` of the settings behind `Guarded`.
//!
//! Pattern: none (tests).

mod module_support;

use fs_rpc::Guarded;
use fs_settings::MemoryStore;
use module_support::{connect, core, ports, run};

/// Settings keeps no log: no change has a command, so the wrapper takes nothing back, for the person either.
#[test]
fn a_revert_of_settings_is_an_unknown_change() {
    run(async {
        let store = MemoryStore::new();
        let mut g = Guarded::new(core(&store), ports());
        let client = connect(&mut g, "person");
        let mut req = client.revert_request();
        req.get().init_change().set_lo(1);
        let r = req.send().promise.await.expect("answered");
        let a = r.get().unwrap();
        let p = a.get_problem().unwrap();
        let kind = p.get_type().unwrap().to_string().unwrap();
        assert_eq!(
            (a.get_failed(), p.get_status(), kind.as_str()),
            (true, 404, "form-source-unknown-change")
        );
    });
}
