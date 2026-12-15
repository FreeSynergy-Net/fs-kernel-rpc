//! The names a pipe and its companion files get on Windows. Pattern: Value object (a name that cannot collide).
//!
//! Pipe names do not tell upper from lower case, and a name may be 256 characters long. So the encoding keeps only `a-z`, `0-9`
//! and `-`, writes every other byte as `_xx`, and cuts a long name with a hash of the whole: two different texts never give the
//! same name, whatever they contain.

use std::path::Path;

pub(super) use super::super::encode::encode;

pub(super) const PREFIX: &str = r"\\.\pipe\";
/// What every pipe of this suite starts with after the pipe folder: a changeable default (named data, not a literal in each place).
pub(super) const PIPE_STEM: &str = "freesynergy-";

/// `\\.\pipe\freesynergy-<sid>-<program>`.
#[must_use]
pub(super) fn default_name(sid: &str, program: &str) -> String {
    format!("{PREFIX}{PIPE_STEM}{sid}-{}", encode(program))
}

/// A path that already is a pipe name stays; any other path (a `--socket` given as a file) becomes a pipe name made from it,
/// with `_` where the name of a program has `-`, so the two kinds never meet.
#[must_use]
pub(super) fn pipe_name(sid: &str, path: &Path) -> String {
    let text = path.to_string_lossy();
    if text.starts_with(PREFIX) {
        text.into_owned()
    } else {
        format!("{PREFIX}{PIPE_STEM}{sid}_{}", encode(&text))
    }
}

/// The file name (without extension) of a file that belongs to the pipe `name`.
#[must_use]
pub(super) fn companion_stem(name: &str) -> String {
    encode(name.strip_prefix(PREFIX).unwrap_or(name))
}
