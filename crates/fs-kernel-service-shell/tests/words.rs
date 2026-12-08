//! T8, the ends without serving: `--help` 0, bad words 2, no owner 1 with the line about the person.

mod support;

use std::process::ExitCode;

use fs_kernel_service_shell::{Words, serve};
use support::{Me, NoMe, Start};

fn code(c: ExitCode) -> String {
    format!("{c:?}")
}

#[test]
fn help_is_0_and_a_mistake_in_the_words_is_2_and_nothing_starts() {
    let start = Start::default();
    for (words, exit) in [
        (&["--help"][..], ExitCode::SUCCESS),
        (&["--nonsense"][..], ExitCode::from(2)),
        (&["--socket"][..], ExitCode::from(2)),
        (&["--actor", "urn:x"][..], ExitCode::from(2)),
    ] {
        let mut err = Vec::new();
        let words: Words = words.iter().collect();
        let got = serve(&start, words.clone(), &Me, &mut err);
        assert_eq!(code(got), code(exit), "{words:?}");
    }
    assert!(start.0.borrow().is_empty());
}

#[test]
fn without_an_owner_it_is_1_with_one_line_and_no_socket_and_no_folder() {
    let dir = tempfile::tempdir().unwrap();
    let (socket, data) = (dir.path().join("s"), dir.path().join("data"));
    let start = Start::default();
    let mut err = Vec::new();
    let words: Words = [
        "serve".as_ref(),
        "--socket".as_ref(),
        socket.as_os_str(),
        "--data".as_ref(),
        data.as_os_str(),
    ]
    .into_iter()
    .collect::<Vec<&std::ffi::OsStr>>()
    .into_iter()
    .collect();
    let got = serve(&start, words, &NoMe, &mut err);
    assert_eq!(code(got), code(ExitCode::FAILURE));
    let said = String::from_utf8(err).unwrap();
    assert!(
        said.starts_with("fs-note-service: person service has no \"me\" yet")
            && said.contains("owner-no-me")
            && said.lines().count() == 1,
        "{said}"
    );
    assert!(!socket.exists() && !data.exists() && start.0.borrow().is_empty());
}
