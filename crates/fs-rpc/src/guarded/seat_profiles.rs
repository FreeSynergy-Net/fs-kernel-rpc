//! The standing profiles `seat.<provider>` of the module seats: who may call which seat-only command, as DATA.
//!
//! Pattern: Strategy ([`ShippedProfiles`]) over a table parsed once from TOML (the catalog data file of the module that is
//! called). Deviation: none. The code names no module and no command; it keeps only the floor (a seat-only command answers
//! nobody without the module seat, see the audience of the contract).
//!
//! ```toml
//! # one table per calling module (its provider name); the profile is `seat.<name>`
//! [group]
//! commands = ["person.facts"]
//! ```

use std::collections::HashMap;
use std::fmt;

use fs_kernel_interfaces::object::{ProfileRef, SEAT_PROFILE_PREFIX};
use fs_kernel_types::{CheckedName as _, CommandKey};

use super::shipped::ShippedProfiles;

/// Pattern: Value Object - the data file of the seat profiles is not usable (the whole file is refused).
#[derive(Debug)]
pub struct BadSeatProfiles(String);

impl fmt::Display for BadSeatProfiles {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "seat profiles: {}", self.0)
    }
}

impl std::error::Error for BadSeatProfiles {}

/// Pattern: Strategy - the profiles `seat.<provider>` and the command keys each lists. EVERY name under the reserved prefix is
/// answered here, one that is not listed with nothing (so a store behind can never widen a seat).
#[derive(Clone, Debug, Default)]
pub struct SeatProfiles {
    listed: HashMap<String, Vec<CommandKey>>,
}

impl SeatProfiles {
    /// The profiles of `text` (TOML, see the module).
    ///
    /// # Errors
    /// Not TOML, a table without `commands`, a name that is no profile name, a key that is no command key.
    pub fn from_toml(text: &str) -> Result<Self, BadSeatProfiles> {
        let bad = |why: String| BadSeatProfiles(why);
        let table: toml::Table = text
            .parse()
            .map_err(|e: toml::de::Error| bad(e.to_string()))?;
        let mut listed = HashMap::new();
        for (provider, entry) in table {
            let name = format!("{SEAT_PROFILE_PREFIX}{provider}");
            let profile =
                ProfileRef::named(&name).map_err(|_| bad(format!("{name}: no profile name")))?;
            let keys = entry
                .get("commands")
                .and_then(toml::Value::as_array)
                .ok_or_else(|| bad(format!("{name}: no `commands` list")))?;
            let mut commands = Vec::new();
            for key in keys {
                let key = key
                    .as_str()
                    .ok_or_else(|| bad(format!("{name}: a key is no text")))?;
                commands.push(
                    CommandKey::parse(key)
                        .map_err(|_| bad(format!("{name}: {key}: no command key")))?,
                );
            }
            listed.insert(profile.name().to_owned(), commands);
        }
        Ok(Self { listed })
    }
}

impl SeatProfiles {
    /// Whether the profile `seat.<provider>` lists `command`. Exact match; a profile that is not listed lists nothing.
    #[must_use]
    pub fn lists(&self, profile: &ProfileRef, command: &str) -> bool {
        self.commands(profile)
            .is_some_and(|keys| keys.iter().any(|key| key.as_str() == command))
    }
}

impl ShippedProfiles for SeatProfiles {
    fn commands(&self, profile: &ProfileRef) -> Option<Vec<CommandKey>> {
        let name = profile.name();
        name.starts_with(SEAT_PROFILE_PREFIX)
            .then(|| self.listed.get(name).cloned().unwrap_or_default())
    }
}
