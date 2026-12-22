//! A release build of the workspace never has the feature `fake` of this crate: a caller made up by hand exists in tests only.
//!
//! Pattern: Specification (the predicate over the output of `cargo tree`, with a control that proves the predicate can see the
//! feature: with the dev edges it must be there).

use std::process::Command;

/// The features of this crate in the tree of the given edge kinds.
fn features(edges: &str) -> String {
    let output = Command::new(env!("CARGO"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["tree", "--workspace", "--edges", edges])
        .args(["--invert", "fs-kernel-way", "--format", "{p} [{f}]"])
        .output()
        .expect("cargo tree does not start");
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
