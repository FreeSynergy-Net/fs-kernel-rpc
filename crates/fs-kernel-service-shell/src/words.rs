//! The words of the command line of a module service.
//!
//! Pattern: Value Object with its own parser over [`fs_rpc::ServerOptions`].

use std::ffi::OsString;
use std::path::PathBuf;

use fs_rpc::ServerOptions;

use crate::ModuleName;

/// Pattern: Value Object - the words after the program name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Words(Vec<OsString>);

/// What the words ask for.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Asked {
    Help,
    Serve {
        sample: bool,
        socket: PathBuf,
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

    /// A leading `serve` is dropped, `--sample` is the shell's own word, `--data` defaults to `default_data` (without one
    /// and without `--data` only a sample starts), and nobody names an actor.
    pub(crate) fn asked(
        self,
        module: ModuleName,
        default_data: Option<PathBuf>,
    ) -> Result<Asked, String> {
        let mut words = self.0;
        if words.first().is_some_and(|w| w == "serve") {
            words.remove(0);
        }
        if words.iter().any(|w| {
            let w = w.to_string_lossy();
            w == "--actor" || w.starts_with("--actor=")
        }) {
            return Err("there is no --actor: nobody names an actor".into());
        }
        let sample = words.iter().any(|w| w == "--sample");
        words.retain(|w| w != "--sample");
        let mut named = words.iter().any(|w| w == "--data");
        if !named && let Some(dir) = default_data {
            words.extend(["--data".into(), dir.into_os_string()]);
            named = true;
        }
        let Some(options) = ServerOptions::parse(&module.socket(sample), words)? else {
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

    use super::{Asked, Words};
    use crate::ModuleName;

    const NOTE: ModuleName = ModuleName::new("note");

    fn asked(words: &[&str]) -> Result<Asked, String> {
        let data = fs_rpc::default_data_dir(&NOTE.data());
        words.iter().collect::<Words>().asked(NOTE, data)
    }

    #[test]
    fn the_sample_has_its_own_socket_and_the_data_folder_is_the_modules() {
        for (words, sample, file) in [
            (&["serve"][..], false, "note.sock"),
            (&["--sample"][..], true, "note-sample.sock"),
        ] {
            // Without a runtime folder there is no default socket: then there is nothing to compare.
            let Ok(Asked::Serve {
                sample: s,
                socket,
                data,
            }) = asked(words)
            else {
                assert!(fs_rpc::default_socket("note").is_none());
                return;
            };
            assert_eq!((s, socket.ends_with(file)), (sample, true), "{socket:?}");
            assert!(data.ends_with("modules/note"), "{data:?}");
        }
    }

    #[test]
    fn without_a_data_folder_nothing_else_is_taken() {
        let words: Words = ["--socket", "/x/s"].iter().collect();
        let got = words.asked(NOTE, None);
        assert!(got.is_err_and(|e| e.contains("--data")));
        let words: Words = ["--socket", "/x/s"].iter().collect();
        let got = words.asked(NOTE, Some(PathBuf::from("/x/d")));
        assert!(matches!(got, Ok(Asked::Serve { data, .. }) if data.as_os_str() == "/x/d"));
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
