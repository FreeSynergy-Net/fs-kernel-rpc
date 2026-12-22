//! Cutting the captured bytes into messages, the text form of a capture, and the compare with the file.
//!
//! Pattern: Golden master (the text file is the master); split from `mod.rs` (300-line rule).

use std::fmt::Write as _;
use std::path::PathBuf;

use super::Tapped;

/// The messages of a stream of Cap'n Proto messages: segment count minus one, the sizes in words, padding, the segments.
/// A rest that is no whole message is returned as the last item (so a cut stream shows up in the compare).
fn cut(bytes: &[u8]) -> Vec<(&[u8], bool)> {
    let word = |at: usize| -> Option<usize> {
        let raw: [u8; 4] = bytes.get(at..at + 4)?.try_into().ok()?;
        usize::try_from(u32::from_le_bytes(raw)).ok()
    };
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let whole = (|| {
            let segments = word(at)? + 1;
            let table = (4 + 4 * segments).next_multiple_of(8);
            let mut words = 0;
            for i in 0..segments {
                words += word(at + 4 + 4 * i)?;
            }
            let end = at + table + words * 8;
            (end <= bytes.len()).then_some(end)
        })();
        if let Some(end) = whole {
            out.push((&bytes[at..end], true));
            at = end;
        } else {
            out.push((&bytes[at..], false));
            break;
        }
    }
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// The readable text inside a message, for the reviewer (derived from the bytes, never compared on its own).
fn gloss(bytes: &[u8]) -> String {
    let shown: String = bytes
        .iter()
        .map(|b| match b {
            0x20..=0x7e => char::from(*b),
            0x1f => '|',
            0x1e => '^',
            _ => '.',
        })
        .collect();
    let mut runs = shown.split('.').filter(|run| run.len() >= 3);
    runs.next()
        .map(|first| {
            std::iter::once(first)
                .chain(runs)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default()
}

fn direction(out: &mut String, label: &str, bytes: &[u8]) {
    for (i, (message, whole)) in cut(bytes).into_iter().enumerate() {
        let rest = if whole { "" } else { " (cut)" };
        let _ = writeln!(
            out,
            "{label} {i}{rest}\n# {}\n{}",
            gloss(message),
            hex(message)
        );
    }
}

/// The readable text of the last message the door sent: the refusal, when the scene ends in one.
pub fn last_reply_gloss(tapped: &Tapped) -> String {
    cut(&tapped.received)
        .last()
        .map(|(message, _)| gloss(message))
        .unwrap_or_default()
}

/// The text of a capture.
pub fn render(name: &str, tapped: &Tapped) -> String {
    let mut out = format!(
        "# fs-rpc golden wire capture: {name}\n# C>S: client to server, S>C: server to client; one Cap'n Proto message per hex line.\n# Regenerate by hand: FS_RPC_GOLDEN_WRITE=1 (see tests/golden/README.md).\n"
    );
    direction(&mut out, "C>S", &tapped.sent);
    direction(&mut out, "S>C", &tapped.received);
    out
}

fn file(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    dir.join(format!("{name}.hex"))
}

/// Compare with the file, or write it when asked to (never in CI).
pub fn compare(name: &str, text: &str) {
    let path = file(name);
    if std::env::var_os("FS_RPC_GOLDEN_WRITE").is_some() {
        assert!(
            std::env::var_os("CI").is_none(),
            "FS_RPC_GOLDEN_WRITE must never run in CI: CI only compares"
        );
        std::fs::write(&path, text).expect("the golden file is written");
        return;
    }
    let golden = std::fs::read_to_string(&path).unwrap_or_else(|_| {
        panic!(
            "no golden file {}: write it with FS_RPC_GOLDEN_WRITE=1",
            path.display()
        )
    });
    assert!(
        golden == text,
        "the wire changed against {}.\n--- golden\n{golden}\n--- now\n{text}",
        path.display()
    );
}
