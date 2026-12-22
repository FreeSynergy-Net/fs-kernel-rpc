//! Which module may read which kinds at which over a socket, and how long one ask takes.
//!
//! Pattern: Allow List read from a named data default (`data/socket_links.toml`); a bad file refuses whole.

use std::io;
use std::time::Duration;

use fs_kernel_rights::KindSet;
use fs_kernel_types::{CheckedName as _, KindName, ProviderName};

const SHIPPED: &str = include_str!("../../../data/socket_links.toml");

/// One listed pair.
struct Pair {
    reader: ProviderName,
    neighbour: ProviderName,
    kinds: KindSet,
}

/// Pattern: Allow List - the listed pairs and the time limit of an ask.
pub(super) struct Pairs {
    pairs: Vec<Pair>,
    answer: Duration,
}

fn bad(why: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("socket links list: {why}"),
    )
}

fn module(row: &toml::Table, key: &str) -> io::Result<ProviderName> {
    let name = row.get(key).and_then(toml::Value::as_str);
    ProviderName::parse(name.ok_or_else(|| bad("a pair names no module"))?)
        .map_err(|_| bad("not a module name"))
}

fn pair(row: &toml::Value) -> io::Result<Pair> {
    let row = row.as_table().ok_or_else(|| bad("a pair is no table"))?;
    let kinds = row.get("kinds").and_then(toml::Value::as_array);
    let kinds = kinds
        .ok_or_else(|| bad("a pair names no kinds"))?
        .iter()
        .map(|k| {
            let word = k.as_str().ok_or_else(|| bad("a kind is no text"))?;
            KindName::parse(word).map_err(|_| bad("not a kind"))
        })
        .collect::<io::Result<Vec<_>>>()?;
    Ok(Pair {
        reader: module(row, "reader")?,
        neighbour: module(row, "neighbour")?,
        kinds: KindSet::of(kinds),
    })
}

impl Pairs {
    /// The list shipped with this crate.
    pub(super) fn shipped() -> io::Result<Self> {
        Self::parse(SHIPPED)
    }

    /// The list in `text`.
    pub(super) fn parse(text: &str) -> io::Result<Self> {
        let table: toml::Table = text.parse().map_err(|_| bad("not TOML"))?;
        let answer = table
            .get("answer_ms")
            .and_then(toml::Value::as_integer)
            .and_then(|ms| u64::try_from(ms).ok())
            .filter(|ms| *ms > 0)
            .ok_or_else(|| bad("no `answer_ms`"))?;
        let rows = table.get("pair").and_then(toml::Value::as_array);
        let pairs = rows
            .into_iter()
            .flatten()
            .map(pair)
            .collect::<io::Result<_>>()?;
        Ok(Self {
            pairs,
            answer: Duration::from_millis(answer),
        })
    }

    /// The kinds `reader` may read at `neighbour`; `None` when the pair is not listed (nobody reads itself).
    pub(super) fn kinds(
        &self,
        reader: &ProviderName,
        neighbour: &ProviderName,
    ) -> Option<&KindSet> {
        if reader == neighbour {
            return None;
        }
        self.pairs
            .iter()
            .find(|p| p.reader == *reader && p.neighbour == *neighbour)
            .map(|p| &p.kinds)
    }

    /// The time limit of one ask.
    pub(super) fn answer(&self) -> Duration {
        self.answer
    }
}
