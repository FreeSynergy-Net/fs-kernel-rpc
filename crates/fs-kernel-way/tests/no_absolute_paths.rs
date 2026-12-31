//! No `Cargo.toml` of this workspace names a dependency by an ABSOLUTE path: such a head runs on one machine only and collides with the
//! checkout of a neighbour. A tree has no `[patch]` with a path and no `.cargo/config.toml` either, unless it is a LOCAL working tree
//! (env `FS_LOCAL_TREE=1`, set by a person at a local checkout, never by a workflow): the gate fails closed, so CI runs it without being told.
//!
//! Pattern: Specification (a rule of the gate as a test, §7a.14). A relative `[patch]` to a neighbour checkout is allowed while the
//! crates are not on the registry; it is removed before any push. The predicates are plain functions, and the fixtures below prove
//! that each one can fail.

use std::fs;
use std::path::{Path, PathBuf};

fn manifests(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("a folder of the repo") {
        let path = entry.expect("an entry").path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "target" && name != ".git" {
                manifests(&path, out);
            }
        } else if name == "Cargo.toml" {
            out.push(path);
        }
    }
}

/// True when a line names a dependency path that starts at a filesystem root (Unix `/`, Windows `C:\` or `C:/`), with or without
/// spaces around the `=`.
fn names_absolute_path(text: &str) -> bool {
    text.lines().any(|line| {
        let compact: String = line.chars().filter(|c| !c.is_whitespace()).collect();
        let Some(rest) = compact
            .split("path=\"")
            .nth(1)
            .or_else(|| compact.split("path='").nth(1))
        else {
            return false;
        };
        let bytes = rest.as_bytes();
        rest.starts_with('/')
            || rest.starts_with('\\')
            || (bytes.len() >= 3
                && bytes[0].is_ascii_alphabetic()
                && bytes[1] == b':'
                && (bytes[2] == b'\\' || bytes[2] == b'/'))
    })
}

/// True when a `[patch...]` table of the manifest holds a `path =` entry (a neighbour checkout).
fn patches_with_a_path(text: &str) -> bool {
    let mut in_patch = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_patch = line.starts_with("[patch");
        } else if in_patch && {
            let compact: String = line.chars().filter(|c| !c.is_whitespace()).collect();
            compact.contains("path=\"") || compact.contains("path='")
        } {
            return true;
        }
    }
    false
}

/// A local working tree says so (`FS_LOCAL_TREE=1`); anything else, CI included, is a tree that may be pushed.
fn local_tree() -> bool {
    std::env::var("FS_LOCAL_TREE").is_ok_and(|value| value == "1")
}

#[test]
fn no_cargo_toml_names_an_absolute_path() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    manifests(&root, &mut files);
    assert!(files.len() >= 4, "the scan did not find the manifests");
    for file in files {
        let text = fs::read_to_string(&file).expect("a manifest");
        assert!(
            !names_absolute_path(&text),
            "{} names an absolute path",
            file.display()
        );
    }
}

#[test]
fn a_tree_has_no_patch_with_a_path_and_no_cargo_config_unless_it_is_local() {
    if local_tree() {
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    manifests(&root, &mut files);
    for file in files {
        let text = fs::read_to_string(&file).expect("a manifest");
        assert!(
            !patches_with_a_path(&text),
            "{} patches a crate with a path",
            file.display()
        );
    }
    let config = root.join(".cargo/config.toml");
    let text = fs::read_to_string(&config).unwrap_or_default();
    if let Some(line) = config_line_outside_the_allow_list(&text) {
        panic!(
            "a pushed .cargo/config.toml holds `{line}`: only [profile.*] and the https index of [registries.freesynergy] are allowed"
        );
    }
}

/// The ALLOW LIST of a pushed `.cargo/config.toml`: comments, blank lines, `[profile.*]` tables with only the keys `debug`,
/// `incremental`, `strip`, `lto` and a plain value, and the table `[registries.freesynergy]` with ONE key, `index` equal to
/// exactly the sparse index URL of the Repository repo. Any other table (`[patch]`, `[source]`, `[env]`,
/// `[build]`, `[target]`), any other registry, any key before the first table (`paths = ..`) and any other key of the
/// registry table is the first line this returns.
/// A profile key of the allow list: `debug`, `incremental`, `strip` or `lto` with a plain value (a word, a number, a string).
fn profile_key_is_plain(line: &str) -> bool {
    let line = line.split('#').next().unwrap_or("").trim();
    let Some((key, value)) = line.split_once('=') else {
        return false;
    };
    let value = value.trim();
    ["debug", "incremental", "strip", "lto"].contains(&key.trim())
        && !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '"' | '-' | '_'))
}

fn config_line_outside_the_allow_list(text: &str) -> Option<String> {
    #[derive(PartialEq)]
    enum Table {
        None,
        Profile,
        Registry,
    }
    let mut table = Table::None;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            let name = line.trim_start_matches('[').trim_start();
            table = if name.starts_with("profile.") || name.starts_with("profile]") {
                Table::Profile
            } else if line == "[registries.freesynergy]" {
                Table::Registry
            } else {
                return Some(line.to_owned());
            };
        } else {
            let allowed = match table {
                Table::Profile => profile_key_is_plain(line),
                Table::Registry => {
                    line == "index = \"sparse+https://raw.githubusercontent.com/FreeSynergy-Net/Repository/main/crates/\""
                }
                Table::None => false,
            };
            if !allowed {
                return Some(line.to_owned());
            }
        }
    }
    None
}

#[test]
fn fixtures_the_absolute_path_check_can_fail() {
    assert!(names_absolute_path("fs-x = { path = \"/home/a/fs-x\" }"));
    assert!(names_absolute_path("fs-x = { path=\"/home/a/fs-x\" }"));
    assert!(names_absolute_path(
        "fs-x = { path = \"C:\\\\work\\\\fs-x\" }"
    ));
    assert!(names_absolute_path("fs-x = { path = \"C:/work/fs-x\" }"));
    assert!(names_absolute_path("fs-x = { path = '/home/a/fs-x' }"));
    assert!(names_absolute_path("fs-x = {\tpath\t=\t\"/home/a/fs-x\" }"));
    assert!(!names_absolute_path("fs-x = { path = \"../fs-x\" }"));
    assert!(!names_absolute_path("fs-x = \"0.1.0\""));
}

#[test]
fn fixtures_the_patch_check_can_fail() {
    assert!(patches_with_a_path(
        "[patch.crates-io]\nfs-x = { path = \"../fs-x\" }\n"
    ));
    assert!(patches_with_a_path(
        "[patch.crates-io]\nfs-x = { path = '../fs-x' }\n"
    ));
    assert!(patches_with_a_path(
        "[patch.crates-io]\nfs-x = {\tpath\t=\t\"../fs-x\" }\n"
    ));
    assert!(!patches_with_a_path(
        "[dependencies]\nfs-x = { path = \"../fs-x\" }\n"
    ));
    assert!(!patches_with_a_path(
        "[patch.crates-io]\n[dependencies]\nfs-x = \"0.1.0\"\n"
    ));
}

#[test]
fn fixtures_the_cargo_config_allow_list_can_fail() {
    assert!(
        config_line_outside_the_allow_list("[profile.dev]\ndebug = \"line-tables-only\"\n")
            .is_none()
    );
    assert!(
        config_line_outside_the_allow_list("# c\n\n[profile.dev.package.\"*\"]\ndebug = false\n")
            .is_none()
    );
    assert!(
        config_line_outside_the_allow_list("[patch.crates-io]\nfs-x = { path = \"../fs-x\" }\n")
            .is_some()
    );
    assert!(config_line_outside_the_allow_list("paths = [\"../fs-x\"]\n").is_some());
    assert!(config_line_outside_the_allow_list("[profile.dev]\n[env]\nX = \"1\"\n").is_some());
    assert!(
        config_line_outside_the_allow_list("[source.crates-io]\nreplace-with = \"x\"\n").is_some()
    );
}

#[test]
fn fixtures_the_cargo_config_registry_row_can_fail() {
    assert!(
        config_line_outside_the_allow_list(
            "[registries.freesynergy]\nindex = \"sparse+https://raw.githubusercontent.com/FreeSynergy-Net/Repository/main/crates/\"\n"
        )
        .is_none()
    );
    assert!(
        config_line_outside_the_allow_list(
            "[registries.freesynergy]\nindex = \"file:///home/a/r\"\n"
        )
        .is_some()
    );
    assert!(
        config_line_outside_the_allow_list("[registries.other]\nindex = \"https://x\"\n").is_some()
    );
    assert!(
        config_line_outside_the_allow_list("[registries.freesynergy]\ntoken = \"x\"\n").is_some()
    );
}

#[test]
fn fixtures_the_cargo_config_keys_can_fail() {
    assert!(config_line_outside_the_allow_list("[profile.dev]\nrustflags = \"-Zx\"\n").is_some());
    assert!(config_line_outside_the_allow_list("[profile.dev]\ndebug = \"../x\"\n").is_some());
    assert!(
        config_line_outside_the_allow_list(
            "[registries.freesynergy]\nindex = \"https://github.com/other/repo\"\n"
        )
        .is_some()
    );
    assert!(
        config_line_outside_the_allow_list("[profile.release]\nlto = \"thin\"\nstrip = true\n")
            .is_none()
    );
}
