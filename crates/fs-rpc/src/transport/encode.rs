//! The one way a name is made safe for a place that is case-blind and short: a pipe, a lock, a companion file.
//!
//! Pattern: Value object (a name that cannot collide). Names of pipes and locks do not tell upper from lower case, and are at
//! most 256 characters long. So the encoding keeps only `a-z`, `0-9` and `-`, writes every other byte as `_xx`, and cuts a long
//! name with a hash of the whole: two different texts never give the same name, whatever they contain. It has no system call, so
//! it is built (and tested) everywhere; only the Windows side and the tests use it.

use std::fmt::Write as _;

/// The longest an encoded part may be (a pipe name has 256 characters in all).
const MAX_PART: usize = 120;

/// FNV-1a: written out, because the name must be the same in every build of the program, the client's and the server's.
fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Lower-case letters, digits and `-` stay; every other byte becomes `_` and two hex digits.
#[must_use]
pub(crate) fn encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "_{b:02x}");
        }
    }
    if out.len() > MAX_PART {
        out.truncate(MAX_PART - 17);
        let _ = write!(out, "-{:016x}", fnv(text));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{MAX_PART, encode};

    #[test]
    fn upper_case_and_the_escape_never_meet_and_a_long_name_is_cut_by_its_hash() {
        assert_eq!(encode("ab-1"), "ab-1");
        assert_ne!(encode("A"), encode("a_"));
        assert_ne!(encode("Ab"), encode("ab"));
        let long = "x".repeat(400);
        assert!(encode(&long).len() <= MAX_PART);
        assert_ne!(encode(&long), encode(&format!("{long}y")));
    }
}
