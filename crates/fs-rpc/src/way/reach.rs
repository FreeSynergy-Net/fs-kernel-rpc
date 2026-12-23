//! A way together with an address THAT WAY made: where a program is reached, as one value.
//!
//! Pattern: Value Object - the pair cannot be mixed up (an address of the Unix way never meets the pipe way), so every entry point
//! of the door that used to take a socket path takes one `Reach`. The way is handed in by the caller (built ONCE at the program
//! start); nothing here picks "the way of this system".

use std::io;
use std::path::Path;
use std::sync::Arc;

use fs_kernel_types::ProviderName;
use fs_kernel_way::{CompanionPart, Link, Listener, Way, WayAddress};

/// A way that can be shared with the threads that serve a module (the OS ways are plain values).
pub type SharedWay = Arc<dyn Way + Send + Sync>;

/// Where a program is reached: a way and the address on it.
#[derive(Clone)]
pub struct Reach {
    way: SharedWay,
    at: WayAddress,
}

impl std::fmt::Debug for Reach {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reach")
            .field("at", &self.at)
            .finish_non_exhaustive()
    }
}

impl Reach {
    /// The place `at` on `way`; `at` is an address of that way (made by [`Way::address`] or named by the person for it).
    #[must_use]
    pub fn new(way: SharedWay, at: WayAddress) -> Self {
        Self { way, at }
    }

    /// The place the person named in `text` on `way` (`--socket TEXT`): a socket path on Unix, a pipe name on Windows. The way
    /// reads the text when it listens or connects and refuses what is no place of its own.
    #[must_use]
    pub fn named(way: SharedWay, text: &str) -> Self {
        Self::new(way, WayAddress::of_way(text))
    }

    /// The default place of `program` on `way`; `None` when the way has none here.
    #[must_use]
    pub fn default_of(way: SharedWay, program: &ProviderName) -> Option<Self> {
        let at = way.address(program)?;
        Some(Self { way, at })
    }

    /// The way.
    #[must_use]
    pub fn way(&self) -> &dyn Way {
        &*self.way
    }

    /// The address on the way.
    #[must_use]
    pub const fn address(&self) -> &WayAddress {
        &self.at
    }

    /// The address text as a path, for the files that belong to it (heartbeat, companions) and the per-system process jobs.
    #[must_use]
    pub fn path(&self) -> &Path {
        Path::new(self.at.text())
    }

    /// The second place of this server for `part` (`beat`), made by the way; `None` when the way has none.
    #[must_use]
    pub fn companion(&self, part: CompanionPart) -> Option<WayAddress> {
        self.way.companion(&self.at, part)
    }

    /// Listens here.
    ///
    /// # Errors
    /// As [`Way::listen`].
    pub async fn listen(&self) -> io::Result<Box<dyn Listener>> {
        self.way.listen(&self.at).await
    }

    /// Connects here.
    ///
    /// # Errors
    /// As [`Way::connect`].
    pub async fn connect(&self) -> io::Result<Box<dyn Link>> {
        self.way.connect(&self.at).await
    }
}

/// Equal by the address: a program holds one way, so two reaches of it with the same address are the same place.
impl PartialEq for Reach {
    fn eq(&self, other: &Self) -> bool {
        self.at == other.at
    }
}

impl Eq for Reach {}

impl std::fmt::Display for Reach {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.at.fmt(f)
    }
}
