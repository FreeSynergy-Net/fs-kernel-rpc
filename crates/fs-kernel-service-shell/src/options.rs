//! How a program's server starts: its arguments and where its data lives.
//!
//! Pattern: Factory — [`ServerOptions`] from the command line and the environment, the same for every
//! program. The data directory holds people's data, so it is treated like the socket: 0700, and an
//! existing one others can reach is refused.

use std::ffi::OsString;
use std::path::PathBuf;

use fs_kernel_types::{CheckedName as _, ProviderName};
use fs_rpc::{Reach, SharedWay};

/// The acting person when none is named: the owner of this device.
pub const LOCAL_OWNER: &str = "https://local.invalid/users/owner";

/// What a program's server was started with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerOptions {
    /// The place to listen on: the way this program was started with and the address on it (`--socket TEXT` names one).
    pub socket: Reach,
    /// The data directory. Raw, as typed: pass it through [`PrivateDataDir::prepare`](fs_kernel_trusted_path::PrivateDataDir::prepare) and use what that answers.
    pub data: PathBuf,
    /// IRI of the acting person, written to the log. Not a verified identity.
    pub actor: String,
    /// Instance domain for the IRIs of new objects (ADR 0027); `None` = the program's default.
    pub instance: Option<String>,
    /// The facet this program shows (`--facet NAME`, see [`parse_facet`]); `None` = the program's own.
    pub facet: Option<String>,
}

/// The flag that names the facet, for the server and the window alike.
pub const FACET_FLAG: &str = "--facet";

/// A facet name as the link `fs-<facet>` (ADR 0063) carries it: lower-case ASCII letters and digits, with inner hyphens, 63
/// bytes at most. The one parser of this value: the server ([`ServerOptions::parse`]) and the apps (a window that starts)
/// both read it here.
///
/// # Errors
/// The value is no facet name.
pub fn parse_facet(value: &str) -> Result<String, String> {
    let fine = !value.is_empty()
        && value.len() <= 63
        && !value.starts_with('-')
        && !value.ends_with('-')
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if fine {
        Ok(value.to_owned())
    } else {
        Err(format!(
            "{FACET_FLAG} needs a name of lower-case letters, digits and hyphens, not {value}"
        ))
    }
}

/// The facet in a command line (`--facet NAME`, the last one counts), whatever else it holds: for a program that has its
/// own arguments next to this one.
///
/// # Errors
/// `--facet` without a value, or a value that is no facet name.
pub fn facet_from_args(args: impl IntoIterator<Item = OsString>) -> Result<Option<String>, String> {
    let mut args = args.into_iter();
    let mut facet = None;
    while let Some(arg) = args.next() {
        if arg == FACET_FLAG {
            let value = args
                .next()
                .filter(|v| !v.is_empty() && !v.to_string_lossy().starts_with("--"))
                .ok_or_else(|| format!("{FACET_FLAG} needs a value"))?;
            facet = Some(parse_facet(&value.to_string_lossy())?);
        }
    }
    Ok(facet)
}

/// Where the data of `program` lives when nobody says otherwise: `$XDG_DATA_HOME/freesynergy/<program>`, else below
/// `$HOME/.local/share` (Unix); `%LOCALAPPDATA%\FreeSynergy\<program>` (Windows).
#[must_use]
pub fn default_data_dir(program: &str) -> Option<PathBuf> {
    system_data_dir(program)
}

/// Where a program's data lives by default: `$XDG_DATA_HOME` or `$HOME/.local/share`, then `freesynergy/<program>`.
#[cfg(unix)]
fn system_data_dir(program: &str) -> Option<PathBuf> {
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    let base = set("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| set("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(base.join("freesynergy").join(program))
}

/// Where a program's data lives by default: `%LOCALAPPDATA%\FreeSynergy\<program>`.
#[cfg(windows)]
fn system_data_dir(program: &str) -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty())?;
    Some(PathBuf::from(base).join("FreeSynergy").join(program))
}

/// No data folder default on a system without a family crate yet.
#[cfg(not(any(unix, windows)))]
fn system_data_dir(_program: &str) -> Option<PathBuf> {
    None
}

/// A domain as an IRI can carry it: labels of ASCII letters, digits and inner hyphens, 63 bytes each,
/// 253 in all, without a port. The name ends up in `https://<instance>/...`, so anything else would
/// make every new object's IRI wrong, or point it elsewhere. An international name comes as `xn--`.
fn is_domain(name: &str) -> bool {
    name.len() <= 253
        && name.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

impl ServerOptions {
    /// Read `--socket PATH --data DIR --actor IRI --instance DOMAIN --facet NAME`. `Ok(None)` means help was asked for.
    /// `way` is the way of this system: a program takes it from `fs_kernel_service_shell::edge_way()`, never names an OS way.
    ///
    /// # Errors
    /// An unknown argument, a missing or empty value, an instance that is no domain, or a location
    /// that has no default here.
    pub fn parse(
        way: SharedWay,
        program: &ProviderName,
        args: impl IntoIterator<Item = OsString>,
    ) -> Result<Option<Self>, String> {
        let (mut socket, mut data, mut actor, mut instance, mut facet) =
            (None, None, None, None, None);
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let name = arg.to_string_lossy().into_owned();
            let slot = match name.as_str() {
                "--socket" => &mut socket,
                "--data" => &mut data,
                "--actor" => &mut actor,
                "--instance" => &mut instance,
                FACET_FLAG => &mut facet,
                "-h" | "--help" => return Ok(None),
                other => return Err(format!("unknown argument {other}")),
            };
            let value = args
                .next()
                .filter(|v| !v.is_empty() && !v.to_string_lossy().starts_with("--"))
                .ok_or_else(|| format!("{name} needs a value"))?;
            *slot = Some(value);
        }
        let socket = match socket {
            Some(text) => Reach::named(
                way,
                &text
                    .into_string()
                    .map_err(|_| "--socket needs UTF-8 text".to_owned())?,
            ),
            None => Reach::default_of(way, program)
                .ok_or("no default socket (no $XDG_RUNTIME_DIR on Unix): pass --socket")?,
        };
        let data = data
            .map(PathBuf::from)
            .or_else(|| default_data_dir(program.as_str()))
            .ok_or("no $XDG_DATA_HOME or $HOME: pass --data")?;
        let actor = actor.map_or_else(
            || LOCAL_OWNER.to_string(),
            |a| a.to_string_lossy().into_owned(),
        );
        let instance = instance.map(|i| i.to_string_lossy().into_owned());
        if let Some(name) = instance.as_deref().filter(|name| !is_domain(name)) {
            return Err(format!("--instance needs a domain, not {name}"));
        }
        let facet = facet
            .map(|f| parse_facet(&f.to_string_lossy()))
            .transpose()?;
        Ok(Some(Self {
            socket,
            data,
            actor,
            instance,
            facet,
        }))
    }

    /// [`ServerOptions::parse`] of the process arguments (`way` from `fs_kernel_service_shell::edge_way()`). Prints help and exits
    /// with 0, or prints the problem and exits with 2.
    #[must_use]
    pub fn from_env_or_exit(way: SharedWay, program: &ProviderName) -> Self {
        let binary = format!("fs-{program}-server");
        match Self::parse(way, program, std::env::args_os().skip(1)) {
            Ok(Some(options)) => options,
            Ok(None) => {
                println!(
                    "{binary} [--socket PATH] [--data DIR] [--actor IRI] [--instance DOMAIN] [--facet NAME]\nDefaults: $XDG_RUNTIME_DIR/freesynergy/{program}.sock, $XDG_DATA_HOME/freesynergy/{program}, the local owner"
                );
                std::process::exit(0);
            }
            Err(problem) => {
                eprintln!("{binary}: {problem}");
                std::process::exit(2);
            }
        }
    }
}
