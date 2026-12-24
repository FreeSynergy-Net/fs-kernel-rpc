//! Gate row: the implementations of the port `PrivateFolderCheck` that exist in a release tree are only the ones listed here.
//!
//! Pattern: Source scan (a rule of the gate as a test, §7a.14). The port is an `unsafe trait`, so a safe `impl` does not compile
//! (the `compile_fail` row on the trait); this row says which `unsafe impl` may exist at all: a check that answers yes for any path
//! would make the checked type `PrivateDataDir` from an unchecked path (A2 M8, A4 R4). A new implementation is a decision of the
//! advisors and changes `ALLOWED` in the same head. The scan covers every crate of the repo under `crates/`.

use std::fs;
use std::path::{Path, PathBuf};

/// The files that may implement the port, as (path below `crates/`, the implementing type). The OS check of `fs-rpc` (`HostFolderCheck`, the interim home
/// of the OS code until the OS crate carries it) is the one.
const ALLOWED: [(&str, &str); 1] = [("fs-rpc/src/transport/mod.rs", "HostFolderCheck")];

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

#[test]
fn only_listed_checks_implement_the_private_folder_port() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    rust_files(&crates, &mut files);
    let mut found = Vec::new();
    for file in files {
        // this row names the pattern in its own text
        if file
            .file_name()
            .is_some_and(|n| n == "private_folder_impls.rs")
        {
            continue;
        }
        let text = fs::read_to_string(&file).expect("a source file");
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with("//") || !line.contains("PrivateFolderCheck for ") {
                continue;
            }
            let after = line.split("PrivateFolderCheck for ").nth(1).unwrap_or("");
            let name: String = after
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            let rel = file
                .strip_prefix(&crates)
                .expect("below crates")
                .to_string_lossy()
                .replace('\\', "/");
            found.push((rel, name));
        }
    }
    found.sort();
    let allowed: Vec<(String, String)> = ALLOWED
        .iter()
        .map(|(f, t)| ((*f).to_owned(), (*t).to_owned()))
        .collect();
    assert_eq!(
        found, allowed,
        "an implementation of PrivateFolderCheck outside the allowed list"
    );
}
