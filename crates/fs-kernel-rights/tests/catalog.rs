//! Pattern: Arrange-Act-Assert (rights by name: the one shipped name, an unknown name refused, a taken name refused).

use fs_kernel_interfaces::module::{Actor, Caller, Context};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_rights::{OWNER_ONLY, RightsCatalog};

fn connection(who: fs_kernel_types::PersonRef) -> Context {
    let caller = Caller::Connection {
        system_id: "1000".into(),
        system_name: None,
    };
    Context::from_connection(caller, Actor::Person, who)
}

#[test]
fn owner_only_hides_everything_from_a_stranger() {
    let owner = person("https://example.net/people/ada");
    let stranger = person("https://example.net/people/bob");
    let rules = RightsCatalog::standard()
        .rules(OWNER_ONLY, &owner)
        .expect("the shipped name");
    assert!(
        rules.hidden(&connection(stranger), "r1", "title").is_some(),
        "a stranger sees nothing"
    );
}

#[test]
fn an_unknown_name_is_refused_so_a_host_would_not_start() {
    let owner = person("https://example.net/people/ada");
    let found = RightsCatalog::standard().rules("everyone", &owner);
    let no = found.err().expect("refused");
    assert_eq!(no.name(), "everyone");
    assert!(no.to_string().contains("everyone"));
}
