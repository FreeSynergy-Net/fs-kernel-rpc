//! The words of the command line of a module service.
//!
//! Pattern: Value Object with its own parser over [`ServerOptions`](crate::ServerOptions).

use std::ffi::OsString;
use std::path::PathBuf;

use fs_rpc::{Reach, SharedWay};

use crate::options::ServerOptions;

use crate::{ModuleName, Switch};

/// The words the shell refuses instead of reading and dropping them, each with its reason.
const REFUSED: &[(&str, &str)] = &[
    ("--actor", "nobody names an actor"),
    (
        "--instance",
        "no service of this shell takes an instance domain",
    ),
    ("--facet", "no service of this shell takes a facet"),
];

/// Pattern: Value Object - the words after the program name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Words(Vec<OsString>);

/// What the words ask for.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Asked {
    Help,
    Serve {
        sample: bool,
        socket: Reach,
        data: PathBuf,
    },
}

impl<W: Into<OsString>> FromIterator<W> for Words {
    fn from_iter<I: IntoIterator<Item = W>>(words: I) -> Self {
        Self(words.into_iter().map(Into::into).collect())
    }
}

impl Words {
    /// The words of this process.
    #[must_use]
    pub fn from_env() -> Self {
        std::env::args_os().skip(1).collect()
    }

    /// Take the service's own `switch` out of the words; `true`: it was there. A word that stands where `--socket` or
    /// `--data` wants its value is left, so that stays a mistake.
    pub fn take(&mut self, switch: Switch) -> bool {
        let before = self.0.len();
        let mut value_next = false;
        self.0.retain(|w| {
            let keep = value_next || w != switch.word();
            value_next = w == "--socket" || w == "--data";
            keep
        });
        self.0.len() < before
    }

    /// A leading `serve` is dropped, `--sample` is the shell's own word, `--data` defaults to `default_data` (without one
    /// and without `--data` only a sample starts), and the words of
    /// [`REFUSED`] are mistakes.
    pub(crate) fn asked(
        self,
        module: ModuleName,
        default_data: Option<PathBuf>,
        way: SharedWay,
    ) -> Result<Asked, String> {
        let mut words = self.0;
        if words.first().is_some_and(|w| w == "serve") {
            words.remove(0);
        }
        let refused = REFUSED.iter().find(|(word, _)| {
            words.iter().any(|w| {
                let w = w.to_string_lossy();
                w.strip_prefix(word)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('='))
            })
        });
        if let Some((word, why)) = refused {
            return Err(format!("there is no {word}: {why}"));
        }
        let sample = words.iter().any(|w| w == "--sample");
        words.retain(|w| w != "--sample");
        let mut named = words.iter().any(|w| w == "--data");
        if !named && let Some(dir) = default_data {
            words.extend(["--data".into(), dir.into_os_string()]);
            named = true;
        }
        let Some(options) = ServerOptions::parse(way, &module.socket(sample), words)? else {
            return Ok(Asked::Help);
        };
        if !named && !sample {
            return Err("there is no default data folder here: pass --data".into());
        }
        Ok(Asked::Serve {
            sample,
            socket: options.socket,
            data: options.data,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use fs_kernel_types::{CheckedName as _, ProviderName};
    use fs_rpc::Reach;

    use super::{Asked, Words};
    use crate::edge::edge_way;
    use crate::{ModuleName, Switch};

    const NOTE: ModuleName = ModuleName::new("note");

    fn provider(name: &str) -> ProviderName {
        ProviderName::parse(name).unwrap()
    }

    fn asked(words: &[&str]) -> Result<Asked, String> {
        let data = crate::options::default_data_dir(&NOTE.data());
        words
            .iter()
            .collect::<Words>()
            .asked(NOTE, data, edge_way())
    }

    #[test]
    fn the_sample_has_its_own_socket_and_the_data_folder_is_the_modules() {
        for (words, sample, name) in [
            (&["serve"][..], false, "note"),
            (&["--sample"][..], true, "note-sample"),
        ] {
            // Without a runtime folder there is no default socket: then there is nothing to compare.
            let Ok(Asked::Serve {
                sample: s,
                socket,
                data,
            }) = asked(words)
            else {
                assert!(Reach::default_of(edge_way(), &provider("note")).is_none());
                continue;
            };
            // The system's own form of the name: a socket file on Unix, a pipe on Windows.
            assert_eq!(
                (s, Some(socket)),
                (sample, Reach::default_of(edge_way(), &provider(name))),
                "{name}"
            );
            assert!(data.ends_with("modules/note"), "{data:?}");
        }
    }

    #[test]
    fn without_a_data_folder_nothing_else_is_taken() {
        let words: Words = ["--socket", "/x/s"].iter().collect();
        let got = words.asked(NOTE, None, edge_way());
        assert!(got.is_err_and(|e| e.contains("--data")));
        let words: Words = ["--socket", "/x/s"].iter().collect();
        let got = words.asked(NOTE, Some(PathBuf::from("/x/d")), edge_way());
        assert!(matches!(got, Ok(Asked::Serve { data, .. }) if data.as_os_str() == "/x/d"));
    }

    #[test]
    fn no_word_is_read_and_then_dropped() {
        for (words, named) in [
            (&["--instance", "example.org"][..], "--instance"),
            (&["--instance"][..], "--instance"),
            (&["--instance=example.org"][..], "--instance"),
            (&["--facet", "notes"][..], "--facet"),
            (&["--sample", "--facet=notes"][..], "--facet"),
            (&["--instance-layer"][..], "--instance-layer"),
        ] {
            assert!(asked(words).is_err_and(|e| e.contains(named)), "{words:?}");
        }
    }

    #[test]
    fn a_switch_is_taken_only_where_no_value_is_wanted() {
        const LAYER: Switch = Switch::new("--instance-layer");
        let mut words: Words = ["serve", "--instance-layer", "--sample"].iter().collect();
        assert!(words.take(LAYER) && !words.take(LAYER));
        assert_eq!(words, ["serve", "--sample"].iter().collect());
        for left in [
            ["--socket", "--instance-layer"],
            ["--data", "--instance-layer"],
        ] {
            let mut words: Words = left.iter().collect();
            assert!(!words.take(LAYER), "{left:?}");
            assert_eq!(words, left.iter().collect());
        }
    }

    #[test]
    fn nobody_names_an_actor() {
        for words in [
            &["--actor", "urn:x"][..],
            &["--actor=urn:x"][..],
            &["serve", "--actor"][..],
        ] {
            assert!(
                asked(words).is_err_and(|e| e.contains("--actor")),
                "{words:?}"
            );
        }
    }
}
