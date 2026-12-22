//! The way of this system, chosen for the composition root.
//!
//! Pattern: Factory - builds the way the platform has.

#[cfg(not(any(unix, windows)))]
use fs_kernel_way::NullWay;
use fs_kernel_way::Way;

/// The way of THIS system, for the composition root: the Unix socket on Unix, the named pipe on Windows, the Null way elsewhere
/// (wasm32). The ONE `cfg` of the choice: it builds the new shape and nothing aliases the old one; #7 moves it into
/// fs-os-unix and fs-os-windows, and the roots register the ways (card in the CHECKLIST, removal at #7).
#[must_use]
pub fn system_way() -> std::rc::Rc<dyn Way> {
    #[cfg(any(unix, windows))]
    {
        std::rc::Rc::new(crate::transport::SystemWay)
    }
    #[cfg(not(any(unix, windows)))]
    {
        std::rc::Rc::new(NullWay)
    }
}
