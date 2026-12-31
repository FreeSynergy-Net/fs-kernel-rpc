//! A release build of the workspace never has the feature `fake` of this crate: a caller made up by hand exists in tests only.
//!
//! Pattern: Specification (the predicate over the output of `cargo tree`, with a control that proves the predicate can see the
//! feature: with the dev edges it must be there).

use std::process::Command;

/// The registry copy of this crate: while the workspace holds the member itself AND a consumer (an OS crate) pulls the released copy,
/// the plain name is ambiguous and the copy that consumers actually build is the registry one.
const REGISTRY_COPY: &str = "sparse+https://raw.githubusercontent.com/FreeSynergy-Net/Repository/main/crates/#fs-kernel-way";

/// `cargo tree` of the reverse tree of `spec` for the given edge kinds.
fn tree(edges: &str, spec: &str) -> std::process::Output {
    Command::new(env!("CARGO"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["tree", "--workspace", "--edges", edges])
        .args(["--invert", spec, "--format", "{p} [{f}]"])
        .output()
        .expect("cargo tree does not start")
}

/// The features of this crate in the tree of the given edge kinds.
fn features(edges: &str) -> String {
    let mut output = tree(edges, "fs-kernel-way");
    if String::from_utf8_lossy(&output.stderr).contains("ambiguous") {
        output = tree(edges, REGISTRY_COPY);
    }
    assert!(
        output.status.success(),
        "cargo tree failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).expect("cargo tree output is not UTF-8");
    text.lines()
        .find(|line| line.starts_with("fs-kernel-way "))
        .expect("the tree names this crate")
        .to_owned()
}

#[test]
fn a_release_tree_has_no_fake_caller() {
    let release = features("normal,build");
    assert!(!release.contains("fake"), "{release}");
}

#[test]
fn the_row_can_see_the_feature_in_the_test_tree() {
    let with_tests = features("normal,build,dev");
    assert!(with_tests.contains("fake"), "{with_tests}");
}
