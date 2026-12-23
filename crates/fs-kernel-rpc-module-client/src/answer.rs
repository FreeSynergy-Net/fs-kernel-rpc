//! What the host does with an answer of a module service: it is FOREIGN data (plan section 4, border 5). Its size is limited, control
//! characters are masked before anything is drawn, and the time for the whole call is limited.
//!
//! Pattern: Value object (`Limits`) + pure functions (no I/O here, so every border has a test).

use std::time::Duration;

/// The borders for one connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The whole call (handshake, all pages): 10 s.
    pub time: Duration,
    /// How long a service that is started now gets to listen and answer its first question (a cold first start: the module makes its
    /// database, its folders; the first start of a session). The ready signal is the socket that answers the version question; it is
    /// polled by fs-rpc until this bound, never a blind sleep. Past it the notice `host-notice-data-unreachable cause=start` stays.
    /// Default from the shipped data `data/cold-start.toml` (30 s); tests set it small (data, never a rerun until green).
    pub start: Duration,
    /// How long a service that listens but does not yet answer its first question (`hello`) is asked again ([`super::cold_wait`]),
    /// with the pauses of the same data. Default from `data/cold-start.toml` (30 s).
    pub answer: Duration,
    /// Records per form: asked for as `limit`; more records than that in the answer refuse the answer.
    pub rows: u32,
    /// Bytes of one text value; a longer text is cut at a character border.
    pub text: usize,
    /// Values per channel of one record (the rest is dropped).
    pub values: usize,
    /// Bytes of all text of the answers together; more refuses the answer.
    pub bytes: usize,
    /// Bytes of the log file of a module service at which the next start rotates it to `<module>.log.1`: 1 MiB.
    pub log_bytes: u64,
    /// How often the name of a referred record is asked before it counts as unreachable: 3.
    pub name_tries: u32,
    /// The wait before a failed name is asked again: 500 ms.
    pub name_pause: Duration,
    /// How long a job of a module (install, remove) is followed, and how often it is asked.
    pub job_time: Duration,
    /// The pause between two reads of a job.
    pub job_poll: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        let cold = super::cold_wait::ColdStart::shipped();
        Self {
            time: Duration::from_secs(10),
            start: cold.listen,
            answer: cold.answer,
            rows: 500,
            text: 1024,
            values: 16,
            bytes: 2 * 1024 * 1024,
            log_bytes: 1024 * 1024,
            name_tries: 3,
            name_pause: Duration::from_millis(500),
            job_time: Duration::from_mins(30),
            job_poll: Duration::from_secs(1),
        }
    }
}

impl Limits {
    /// The longest the start of a module service may take altogether: the wait for its listening plus the budget of a call.
    #[must_use]
    pub fn up_ceiling(&self) -> Duration {
        self.start.saturating_add(self.time)
    }
}

/// A character that is shown as `U+FFFD`: every control character (also newline and tab: a label is one line) and the characters
/// that turn the direction of the text around (a name must not read as another one).
fn masked(c: char) -> bool {
    c.is_control() || matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// The text as it may be drawn: masked, then cut to `max` bytes at a character border.
#[must_use]
pub fn clean(text: &str, max: usize) -> String {
    let mut out = String::new();
    for c in text.chars() {
        let c = if masked(c) { '\u{FFFD}' } else { c };
        if out.len() + c.len_utf8() > max {
            break;
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_and_direction_characters_are_masked() {
        assert_eq!(
            clean("a\u{1b}[31mb\nc\td", 100),
            "a\u{FFFD}[31mb\u{FFFD}c\u{FFFD}d"
        );
        assert_eq!(clean("x\u{202E}y", 100), "x\u{FFFD}y");
        assert_eq!(clean("plain Ärger", 100), "plain Ärger");
    }

    #[test]
    fn a_long_text_is_cut_at_a_character_border() {
        assert_eq!(clean("aaaa", 3), "aaa");
        assert_eq!(clean("aÄb", 2), "a");
        assert_eq!(clean("", 0), "");
    }
}
