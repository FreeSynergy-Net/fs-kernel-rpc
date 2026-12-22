//! The AI seat: the name of an AI, the three ports the door asks about it, and the shipped allow list of its profile.
//!
//! Pattern: Value Object ([`AiName`]) + Strategy (the ports [`AiSwitch`], [`StopKi`], [`SecretMarks`], each a Null Object that
//! fails closed) + Strategy for shipped data ([`AiReaderProfile`], one source of [`ShippedProfiles`](super::shipped::ShippedProfiles)).
//! Deviation: none. An AI seat only NARROWS (it is a bot of the connection's person held to `seat.ai.reader`); nothing here widens a right.

use fs_kernel_interfaces::object::ProfileRef;
use fs_kernel_types::CheckedName as _;
use fs_kernel_types::CommandKey;

use super::shipped::ShippedProfiles;

/// The profile every AI seat is held to. Reserved (`seat.` prefix): only the door stamps it, no run starts under it, no
/// connection names it; the door picks it from data.
pub const AI_READER: &str = "seat.ai.reader";

/// The most characters of the name of an AI.
const NAME_MAX: usize = 64;

/// Pattern: Value Object - the name of an AI as the host knows it (`claude-strategy`): attribution only, never a right. Letters,
/// digits, `-`, `_` and `.`; not empty; at most 64 characters (parse, don't validate).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AiName(String);

/// The text was no name of an AI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadAiName;

impl AiName {
    /// # Errors
    /// [`BadAiName`]: empty, longer than 64, or a character that is no letter, digit, `-`, `_` or `.`.
    pub fn parse(text: &str) -> Result<Self, BadAiName> {
        let fits = !text.is_empty()
            && text.len() <= NAME_MAX
            && text
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
        if fits {
            Ok(Self(text.to_owned()))
        } else {
            Err(BadAiName)
        }
    }

    /// The name as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Pattern: Strategy - the human-only switch `fs.mcp.enabled`: may an AI seat exist now? Asked at every seat made and at every
/// call of an AI seat, so a switch turned off ends the seats that exist at their next call.
pub trait AiSwitch {
    /// `true` only when the switch is on.
    fn on(&self) -> bool;
}

impl<F: Fn() -> bool> AiSwitch for F {
    fn on(&self) -> bool {
        self()
    }
}

/// The default: nobody turned the switch on, so it is off (fail closed).
#[derive(Clone, Copy, Debug, Default)]
pub struct AiOff;

impl AiSwitch for AiOff {
    fn on(&self) -> bool {
        false
    }
}

/// Pattern: Strategy - STOP KI: has the person pulled the stop for every AI? Asked like [`AiSwitch`].
pub trait StopKi {
    /// `true` when the stop is pulled.
    fn pulled(&self) -> bool;
}

impl<F: Fn() -> bool> StopKi for F {
    fn pulled(&self) -> bool {
        self()
    }
}

/// The default: nobody said the stop is free, so it is pulled (fail closed).
#[derive(Clone, Copy, Debug, Default)]
pub struct StopKiPulled;

impl StopKi for StopKiPulled {
    fn pulled(&self) -> bool {
        true
    }
}

/// Pattern: Strategy - which fields of a form are secret: they are never shown to an AI seat (a floor no profile weakens).
pub trait SecretMarks {
    /// Whether the field `path` of the form `form` is secret.
    fn secret(&self, form: &str, path: &str) -> bool;
}

impl<F: Fn(&str, &str) -> bool> SecretMarks for F {
    fn secret(&self, form: &str, path: &str) -> bool {
        self(form, path)
    }
}

/// The default: nobody said which fields are secret, so every field is (fail closed: an AI seat is shown no value).
#[derive(Clone, Copy, Debug, Default)]
pub struct EveryFieldSecret;

impl SecretMarks for EveryFieldSecret {
    fn secret(&self, _: &str, _: &str) -> bool {
        true
    }
}

/// Pattern: Strategy (shipped data) - the allow list of [`AI_READER`]: the read commands an AI may call, from a package file
/// that no person writes. An empty list lists nothing (nothing is allowed by silence). List the read words of the kinds (`note.list`), never `form.read`:
/// `form.read` opens EVERY form of the module, so it NEVER clears anything for an AI seat, listed or not (`ai-read-only`; a page is cleared by the read word of the form's kind), and a line that lists it is a security row from both advisors. Put it in front of the store with
/// [`Shipped`](super::shipped::Shipped).
#[derive(Clone, Debug)]
pub struct AiReaderProfile(Vec<CommandKey>);

/// A line of the allow list is no command key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadAllowLine(pub String);

impl AiReaderProfile {
    /// The list from the text of a package file: one command key per line, `#` starts a comment line.
    ///
    /// # Errors
    /// [`BadAllowLine`] for the first line that is no command key: a broken list is no list (fail closed).
    pub fn from_lines(text: &str) -> Result<Self, BadAllowLine> {
        let mut keys = Vec::new();
        for line in text.lines().map(str::trim) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            keys.push(CommandKey::parse(line).map_err(|_| BadAllowLine(line.to_owned()))?);
        }
        Ok(Self(keys))
    }
}

impl ShippedProfiles for AiReaderProfile {
    fn commands(&self, profile: &ProfileRef) -> Option<Vec<CommandKey>> {
        (profile.name() == AI_READER).then(|| self.0.clone())
    }
}
