//! Gate row: a consumer never names an OS way or `own_user_id`; it takes its way from `fs_kernel_service_shell::edge_way()`.
//!
//! Pattern: Source scan (a rule of the gate as a test, §7a.14). Inside this workspace the allowed places are fs-rpc itself and the
//! shell's `edge.rs`; every other file of every crate under `crates/` is a consumer. At the pin round the same rule is run on the
//! consumer repos (card in CHECKLIST.md).

use std::fs;
use std::path::{Path, PathBuf};

/// The names a consumer must not use: the OS ways and the system's own user id.
const FORBIDDEN: [&str; 3] = ["UnixWay", "WindowsWay", "own_user_id"];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("a folder of the workspace") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn is_word(text: &str, at: usize, len: usize) -> bool {
    let before = text[..at].chars().next_back();
    let after = text[at + len..].chars().next();
    let part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    !part(before) && !part(after)
}

/// The files under `crates_dir` that name a forbidden word and are no allowed place, as `(file, word)`.
fn offenders(crates_dir: &Path) -> Vec<(PathBuf, &'static str)> {
    let mut found = Vec::new();
    for krate in fs::read_dir(crates_dir).expect("the crates folder") {
        let krate = krate.expect("a crate").path();
        let name = krate.file_name().unwrap().to_string_lossy().into_owned();
        // fs-rpc owns the ways; its tests and the other crates' tests are the checked consumers only through `src`.
        if name == "fs-rpc" || !krate.join("src").is_dir() {
            continue;
        }
        let mut files = Vec::new();
        rust_files(&krate.join("src"), &mut files);
        for file in files {
            if file.ends_with("fs-kernel-service-shell/src/edge.rs") {
                continue;
            }
            let text = fs::read_to_string(&file).expect("a source file");
            for word in FORBIDDEN {
                if text
                    .match_indices(word)
                    .any(|(at, _)| is_word(&text, at, word.len()))
                {
                    found.push((file.clone(), word));
                }
            }
        }
    }
    found
}

fn crates_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

#[test]
fn no_consumer_names_an_os_way_or_own_user_id() {
    let found = offenders(&crates_dir());
    assert!(
        found.is_empty(),
        "a consumer takes its way from fs_kernel_service_shell::edge_way(): {found:?}"
    );
}

/// Counter-proof: the scan does see a forbidden name in a consumer (a folder made here), and the allowed edge file passes.
#[test]
fn the_scan_finds_a_forbidden_name_and_lets_the_edge_file_pass() {
    let root = tempfile::tempdir().unwrap();
    let src = root.path().join("fs-consumer").join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("main.rs"), "use fs_rpc::UnixWay;\nfn f() {}\n").unwrap();
    let edge = root.path().join("fs-kernel-service-shell").join("src");
    fs::create_dir_all(&edge).unwrap();
    fs::write(edge.join("edge.rs"), "use fs_rpc::UnixWay;\n").unwrap();
    fs::write(src.join("ok.rs"), "fn my_own_user_id_text() {}\n").unwrap();
    let found = offenders(root.path());
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].1, "UnixWay");
}
