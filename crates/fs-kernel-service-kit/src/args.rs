//! Reading the arguments of a command: text values by path, strict (unknown, doubled, missing or a path the module refuses is
//! answered with its reason, never dropped).
//!
//! Pattern: Adapter (the values of an `Invocation` as a checked map of text). Every value of a command is text.

use std::collections::BTreeMap;

use fs_kernel_interfaces::module::Value;

use crate::refusal::{BAD_ARGS, Failure, boxed};

/// The values of a request as (path, text) pairs.
pub type Pairs = [(String, String)];

/// The values of an `Invocation` as [`Pairs`].
#[must_use]
pub fn pairs(args: &[Value]) -> Vec<(String, String)> {
    args.iter()
        .map(|v| (v.path.clone(), v.text.clone()))
        .collect()
}

/// A path a module never takes, with the reason it gives.
#[derive(Debug, Clone, Copy)]
pub struct Refused<'a> {
    /// The argument path.
    pub path: &'a str,
    /// The reason; the answer is `"<path>" is not taken: <why>`.
    pub why: &'a str,
}

/// What a module says about its arguments; usually one `const` per module.
#[derive(Debug, Clone, Copy)]
pub struct ArgRules<'a> {
    /// The paths that are refused with their own reason, whatever a command allows.
    pub refused: &'a [Refused<'a>],
    /// The longest record id, in bytes.
    pub uid_max: usize,
}

impl ArgRules<'_> {
    /// The text values of a request by path.
    ///
    /// # Errors
    /// `bad-arguments` (400) for a refused path, a path that is not in `allowed` or one that comes twice.
    pub fn text_args(
        &self,
        list: &Pairs,
        allowed: &[&str],
    ) -> Result<BTreeMap<String, String>, Failure> {
        let mut out = BTreeMap::new();
        for (path, text) in list {
            if let Some(refused) = self.refused.iter().find(|r| r.path == path) {
                let why = format!("{path:?} is not taken: {}", refused.why);
                return Err(boxed(BAD_ARGS, why, 400));
            }
            if !allowed.contains(&path.as_str()) {
                let why = format!(
                    "unknown argument {path:?} (allowed: {})",
                    allowed.join(", ")
                );
                return Err(boxed(BAD_ARGS, why, 400));
            }
            if out.insert(path.clone(), text.clone()).is_some() {
                let why = format!("argument {path:?} given twice");
                return Err(boxed(BAD_ARGS, why, 400));
            }
        }
        Ok(out)
    }

    /// Check the record id of a command.
    ///
    /// # Errors
    /// `bad-arguments` (400) for an empty id or one longer than `uid_max` bytes.
    pub fn check_uid(&self, uid: &str) -> Result<(), Failure> {
        if uid.is_empty() || uid.len() > self.uid_max {
            let why = format!("`record` must be a uid of 1 to {} bytes", self.uid_max);
            return Err(boxed(BAD_ARGS, why, 400));
        }
        Ok(())
    }
}

/// A required argument out of the map.
///
/// # Errors
/// `bad-arguments` (400) if it is not there.
pub fn take(got: &mut BTreeMap<String, String>, path: &str) -> Result<String, Failure> {
    got.remove(path)
        .ok_or_else(|| boxed(BAD_ARGS, format!("`{path}` is missing"), 400))
}

/// An optional argument out of the map: an empty text is none.
pub fn take_optional(got: &mut BTreeMap<String, String>, path: &str) -> Option<String> {
    got.remove(path).filter(|t| !t.is_empty())
}

/// `expect` as the text of a revision (empty = any).
///
/// # Errors
/// `bad-arguments` (400) if the text is no revision.
pub fn parse_expect(text: &str) -> Result<Option<u64>, Failure> {
    if text.is_empty() {
        return Ok(None);
    }
    text.parse()
        .map(Some)
        .map_err(|_| boxed(BAD_ARGS, "`expect` is not a revision (decimal text)", 400))
}

/// `step` as (run, step): both empty = no step.
///
/// # Errors
/// `bad-arguments` (400) if only one of the two is empty.
pub fn parse_step(run: &str, step: &str) -> Result<Option<(String, String)>, Failure> {
    match (run.is_empty(), step.is_empty()) {
        (true, true) => Ok(None),
        (false, false) => Ok(Some((run.to_owned(), step.to_owned()))),
        _ => Err(boxed(
            BAD_ARGS,
            "`step.run` and `step.step` are both given or both empty",
            400,
        )),
    }
}

#[cfg(test)]
#[path = "args_tests.rs"]
mod tests;
