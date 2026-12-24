//! Options and data directories of the shared RPC side, the parts that are Unix only: what an option cannot use, an instance
//! is a domain, a data directory is for this user alone. The socket tests are in `rpc_socket.rs`.
#![cfg(unix)]

mod reach_support;
mod typed_support;
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;

#[test]
fn options_refuse_what_they_cannot_use() {
    use fs_rpc::ServerOptions;
    let parse = |args: &[&str]| {
        ServerOptions::parse(
            reach_support::os_way(),
            &<fs_kernel_types::ProviderName as fs_kernel_types::CheckedName>::parse("x").unwrap(),
            args.iter().map(std::ffi::OsString::from),
        )
    };
    let full = ["--socket", "/s", "--data", "/d", "--actor", "me"];
    let options = parse(&full).unwrap().unwrap();
    assert_eq!(options.actor, "me");
    assert_eq!(
        options.socket.address().text(),
        "/s",
        "--socket names the place"
    );
    assert_eq!(parse(&["--help"]), Ok(None));
    assert!(parse(&["--nonsense"]).is_err());
    assert!(parse(&["--socket"]).is_err());
    assert!(parse(&["--socket", "--data"]).is_err());
    assert!(parse(&["--socket", "/s", "--data", "/d", "--actor", ""]).is_err());
}

#[test]
fn an_instance_is_a_domain() {
    use fs_rpc::ServerOptions;
    let parse = |name: &str| {
        let args = ["--socket", "/s", "--data", "/d", "--instance", name];
        ServerOptions::parse(
            reach_support::os_way(),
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

#[test]
fn a_data_directory_is_for_this_user_alone() {
    use fs_kernel_trusted_path::PrivateDataDir;
    fn prepare_data_dir(
        p: &std::path::Path,
    ) -> Result<std::path::PathBuf, fs_kernel_trusted_path::DataDirError> {
        PrivateDataDir::prepare(p, &fs_rpc::host_folder_check()).map(|d| d.path().to_path_buf())
    }
    let dir = tempfile::tempdir().unwrap();
    let fresh = dir.path().join("a").join("b");
    assert_eq!(
        prepare_data_dir(&fresh).unwrap(),
        fresh.canonicalize().unwrap()
    );
    let through = dir.path().join("link");
    std::os::unix::fs::symlink(dir.path().join("a"), &through).unwrap();
    assert_eq!(
        prepare_data_dir(&through.join("b")).unwrap(),
        fresh.canonicalize().unwrap(),
        "the path that was checked, not the one through the link"
    );
    let mode = std::fs::metadata(&fresh).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
    // v0.0.3: an open folder of this user is corrected, not refused (tests/rpc_datadir.rs has the rest).
    std::fs::set_permissions(&fresh, PermissionsExt::from_mode(0o755)).unwrap();
    prepare_data_dir(&fresh).unwrap();
    let mode = std::fs::metadata(&fresh).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
}

#[test]
fn a_data_directory_below_a_writable_parent_is_refused() {
    use fs_kernel_trusted_path::PrivateDataDir;
    fn prepare_data_dir(
        p: &std::path::Path,
    ) -> Result<std::path::PathBuf, fs_kernel_trusted_path::DataDirError> {
        PrivateDataDir::prepare(p, &fs_rpc::host_folder_check()).map(|d| d.path().to_path_buf())
    }
    let dir = tempfile::tempdir().unwrap();
    let open = dir.path().join("open");
    std::fs::create_dir(&open).unwrap();
    std::fs::set_permissions(&open, PermissionsExt::from_mode(0o777)).unwrap();
    let refused = prepare_data_dir(&open.join("data")).unwrap_err();
    assert_eq!(refused.kind(), ErrorKind::PermissionDenied);
}

#[test]
fn a_socket_that_is_not_utf8_is_refused_and_never_made_lossy() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    use fs_rpc::ServerOptions;
    let args = [
        OsString::from("--socket"),
        OsString::from_vec(b"/x/\xff".to_vec()),
        OsString::from("--data"),
        OsString::from("/d"),
    ];
    let refused = ServerOptions::parse(
        reach_support::os_way(),
        &<fs_kernel_types::ProviderName as fs_kernel_types::CheckedName>::parse("x").unwrap(),
        args,
    );
    assert_eq!(refused, Err("--socket needs UTF-8 text".to_owned()));
}
