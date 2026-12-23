//! The start options of a module service: `--socket`, `--data`, `--actor`, `--instance`, `--facet`: one parser for the server and for the apps.
//! (They lived in `fs-rpc` up to 0.17.0; the shell owns "how a service starts".)

use std::ffi::OsString;

use fs_kernel_service_shell::{ServerOptions, edge_way, facet_from_args, parse_facet};

fn args(list: &[&str]) -> Vec<OsString> {
    list.iter().map(OsString::from).collect()
}

#[test]
fn the_server_reads_the_facet() {
    let o = ServerOptions::parse(
        edge_way(),
        &<fs_kernel_types::ProviderName as fs_kernel_types::CheckedName>::parse("people").unwrap(),
        args(&["--socket", "s", "--data", "d", "--facet", "identity"]),
    )
    .unwrap()
    .unwrap();
    assert_eq!(o.facet.as_deref(), Some("identity"));
    let o = ServerOptions::parse(
        edge_way(),
        &<fs_kernel_types::ProviderName as fs_kernel_types::CheckedName>::parse("people").unwrap(),
        args(&["--socket", "s", "--data", "d"]),
    )
    .unwrap()
    .unwrap();
    assert_eq!(o.facet, None);
}

#[test]
fn the_apps_read_the_same_value_between_their_own_arguments() {
    let found = facet_from_args(args(&[
        "--window", "main", "--facet", "people", "--zoom", "2",
    ]))
    .unwrap();
    assert_eq!(found.as_deref(), Some("people"));
    assert_eq!(facet_from_args(args(&["--window"])).unwrap(), None);
}

#[test]
fn a_value_that_is_no_facet_name_is_refused_by_both() {
    for bad in ["", "People", "a_b", "-a", "a-", "a b", &"x".repeat(64)] {
        assert!(parse_facet(bad).is_err(), "{bad:?}");
    }
    assert!(facet_from_args(args(&["--facet", "Bad"])).is_err());
    assert!(facet_from_args(args(&["--facet"])).is_err());
    assert!(
        ServerOptions::parse(
            edge_way(),
            &<fs_kernel_types::ProviderName as fs_kernel_types::CheckedName>::parse("p").unwrap(),
            args(&["--socket", "s", "--data", "d", "--facet", "Bad"])
        )
        .is_err()
    );
}

#[test]
fn options_refuse_what_they_cannot_use() {
    let parse = |args: &[&str]| {
        ServerOptions::parse(
            edge_way(),
            &<fs_kernel_types::ProviderName as fs_kernel_types::CheckedName>::parse("x").unwrap(),
            args.iter().map(std::ffi::OsString::from),
        )
    };
    let full = ["--socket", "/s", "--data", "/d", "--actor", "me"];
    let options = parse(&full).unwrap().unwrap();
    assert_eq!(options.actor, "me");
    assert_eq!(parse(&["--help"]), Ok(None));
    assert!(parse(&["--nonsense"]).is_err());
    assert!(parse(&["--socket"]).is_err());
    assert!(parse(&["--socket", "--data"]).is_err());
    assert!(parse(&["--socket", "/s", "--data", "/d", "--actor", ""]).is_err());
}

#[test]
fn an_instance_is_a_domain() {
    let parse = |name: &str| {
        let args = ["--socket", "/s", "--data", "/d", "--instance", name];
        ServerOptions::parse(
            edge_way(),
            &<fs_kernel_types::ProviderName as fs_kernel_types::CheckedName>::parse("x").unwrap(),
            args.map(Into::into),
        )
    };
    for good in [
        "example.org",
        "a.b-c.example",
        "xn--bcher-kva.example",
        "localhost",
    ] {
        let options = parse(good).unwrap().unwrap();
        assert_eq!(options.instance.as_deref(), Some(good));
    }
    let long_label = "a".repeat(64);
    let longest = ["a"; 127].join(".");
    assert_eq!(longest.len(), 253);
    assert!(parse(&longest).is_ok());
    let long_name = ["a"; 128].join(".");
    for bad in [
        "a/b",
        "x y",
        "a@b",
        "a:80",
        "a..b",
        ".a",
        "a.",
        "-a",
        "a-",
        "bücher.example",
        "a?b",
        "a#b",
    ] {
        assert!(parse(bad).is_err(), "{bad}");
    }
    assert!(parse(&long_label).is_err());
    assert!(parse(&long_name).is_err());
}

#[cfg(unix)]
#[test]
fn a_socket_that_is_not_utf8_is_refused_and_never_made_lossy() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let args = [
        OsString::from("--socket"),
        OsString::from_vec(b"/x/\xff".to_vec()),
        OsString::from("--data"),
        OsString::from("/d"),
    ];
    let refused = ServerOptions::parse(
        edge_way(),
        &<fs_kernel_types::ProviderName as fs_kernel_types::CheckedName>::parse("x").unwrap(),
        args,
    );
    assert_eq!(refused, Err("--socket needs UTF-8 text".to_owned()));
}
