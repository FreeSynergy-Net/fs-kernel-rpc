//! K6-b: the problem lists of the port (health, index, profile) name the hidden key and carry a line number; a bot gets neither, a person
//! gets the lists as they are.

mod support;

use std::sync::Arc;

use fs_settings::{Health, MemoryStore, Place, Scope, SettingsStore};
use fs_settings_rpc::{RpcSettingsStore, SettingsService};
use support::{
    HIDDEN, InRun, Listed, Noisy, OPEN, catalog, dir, keys_and_lines, serve_on, serve_per, times,
};

fn client(person: bool) -> (RpcSettingsStore, support::Server, tempfile::TempDir) {
    let tmp = dir();
    let socket = tmp.path().join("n.sock");
    let service = move || {
        let port: Arc<dyn SettingsStore> = Arc::new(Noisy(MemoryStore::new()));
        let none = None::<Arc<MemoryStore>>;
        let mut svc = if person {
            SettingsService::new_os_user_is_person(port, none)
        } else {
            SettingsService::new(port, none)
        };
        svc.catalog = catalog();
        svc
    };
    // The bot reads in a run that may read: without one it reads nothing at all.
    let server = if person {
        serve_on(&socket, service)
    } else {
        serve_per(&socket, move || {
            InRun(service().callers_with(|p| p.with_permits(Listed(&["form.read"]))))
        })
    };
    (RpcSettingsStore::manage(&socket, times()), server, tmp)
}

#[test]
fn a_bot_gets_the_problem_lists_without_the_hidden_key_and_without_lines() {
    let (m, _server, _tmp) = client(false);
    let Health::Defaults(health) = m.health() else {
        panic!("the port serves defaults");
    };
    let lists = [
        health,
        m.index().1,
        m.profile(&Scope::General, Place::Profile, 0).problems,
    ];
    for list in lists {
        assert_eq!(
            keys_and_lines(&list),
            ([OPEN.to_owned()].to_vec(), 0),
            "{list:?}"
        );
    }
}

#[test]
fn a_person_gets_the_problem_lists_whole() {
    let (m, _server, _tmp) = client(true);
    let Health::Defaults(health) = m.health() else {
        panic!("the port serves defaults");
    };
    let lists = [
        health,
        m.index().1,
        m.profile(&Scope::General, Place::Profile, 0).problems,
    ];
    for list in lists {
        assert_eq!(
            keys_and_lines(&list),
            ([HIDDEN, OPEN].map(str::to_owned).to_vec(), 2),
            "{list:?}"
        );
    }
}
