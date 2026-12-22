//! The way a module service is reached on THIS system, built once at the program start.
//!
//! Pattern: Factory - the ONE place of the shell that knows which way the system has: the Unix socket on Unix, the named pipe on
//! Windows, the Null way elsewhere (wasm32). `serve` and `serve_late` (and any consumer, through [`edge_way`]) build it through [`Wanted`](crate::serve::Wanted) and hand it
//! down (the words, the neighbours, the owner); no other file chooses a way and nothing aliases one. It moves to the roots that
//! register the OS ways when they live in their own crates (#7).

#[cfg(not(any(unix, windows)))]
use fs_kernel_way::NullWay;
use fs_rpc::SharedWay;

/// The way of THIS system, for a program's start: what a consumer hands to `ServerOptions::parse`, `Reach::default_of`,
/// `PersonServiceOwner::standard` and the like. The ONE definition; #7 changes only its body (the roots register the OS ways).
#[must_use]
pub fn edge_way() -> SharedWay {
    #[cfg(unix)]
    {
        std::sync::Arc::new(fs_os_unix_way::UnixWay)
    }
    #[cfg(windows)]
    {
        std::sync::Arc::new(fs_rpc::WindowsWay)
    }
    #[cfg(not(any(unix, windows)))]
    {
        std::sync::Arc::new(NullWay)
    }
}
