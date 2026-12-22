//! Where a program listens and how it is reached: one way per system behind [`Way`](fs_kernel_way::Way), plus the per-system
//! places and process jobs that stay private until the OS parts take them (a data folder, a file next to the place, the process
//! of a server, the stop signal). Nothing here aliases "the system": a program is handed the way it uses.
//! Pattern: Facade (declarations).

mod peer;
mod socket;
#[cfg(unix)]
mod unix;
#[cfg(unix)]
mod unix_dir;
#[cfg(unix)]
mod unix_way;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(crate) use windows::{beat, end_server_holding};

pub(super) use peer::bootstrap_for;
pub use peer::{PerConnection, Shared, own_user_id};
pub use socket::companion_path;
#[cfg(unix)]
pub(crate) use unix::{
    companion, default_data_dir, prepare_data_dir, server_pid, stop_signal, terminate,
};
#[cfg(unix)]
pub use unix_way::UnixWay;
#[cfg(windows)]
pub use windows::WindowsWay;
#[cfg(windows)]
pub(crate) use windows::{
    companion, default_data_dir, prepare_data_dir, server_pid, stop_signal, terminate,
};
