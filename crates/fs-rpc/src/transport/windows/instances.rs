//! The server at a pipe, held by the process handle of the pipe's other end.
//!
//! Pattern: Strategy ([`Instances`] of the Windows way) + Proxy (the handle stands for the process). The owner, the program file and
//! "not this process" are checked, and the process is ended, through the ONE handle (`PeerProcess`); no process number is looked up.
//! Without an expected program file nothing can be proven here, so a server of unknown program is never ended (`Unknown`).

use std::io;
use std::path::PathBuf;

use fs_kernel_trusted_path::ImagePath;
use fs_kernel_trusted_path::windows::{EndRefused as PipeRefused, PeerExpectation, PeerProcess};
use fs_kernel_way::{EndRefused, ExpectedProgram, Instance, Instances, WayAddress};
use futures::future::LocalBoxFuture;

use super::connect;
use super::place::plain;
use super::way::WindowsWay;
use crate::spend::Spend;

/// The process on the other end of a pipe; the handle goes with the first end.
struct PipeInstance {
    pid: u32,
    process: Spend<PeerProcess>,
}

impl Instance for PipeInstance {
    fn number_for_report(&self) -> Option<u32> {
        Some(self.pid)
    }

    fn end(&self, expected: &ExpectedProgram) -> Result<(), EndRefused> {
        let ExpectedProgram::ProgramFile(exe) = expected else {
            // The user alone cannot be proven here (the expectation needs the program file): ask the person.
            return Err(EndRefused::Unknown);
        };
        let system = EndRefused::System;
        let image = ImagePath::from_path(&plain(PathBuf::from(exe))).map_err(system)?;
        let wanted = PeerExpectation::of_me(image).map_err(EndRefused::System)?;
        // The handle is consumed by the end; a refusal is remembered, so a second call is refused too (never "ended already").
        self.process
            .end(|process| match process.terminate(&wanted) {
                Ok(_) => Ok(()),
                Err(PipeRefused::OtherOwner) => Err(EndRefused::OtherUser),
                Err(PipeRefused::OtherImage) => Err(EndRefused::OtherProgram),
                Err(PipeRefused::ThisProcess) => Err(EndRefused::ThisProcess),
                Err(PipeRefused::System(e)) => Err(EndRefused::System(e)),
                Err(other) => Err(EndRefused::System(io::Error::other(other.to_string()))),
            })
    }
}

impl Instances for WindowsWay {
    fn find(&self, at: &WayAddress) -> LocalBoxFuture<'_, io::Result<Option<Box<dyn Instance>>>> {
        let path = PathBuf::from(at.text());
        Box::pin(async move {
            let client = connect(&path).await?;
            let process = PeerProcess::of_server(&client)?;
            let pid = process.pid().number();
            Ok(Some(Box::new(PipeInstance {
                pid,
                process: Spend::new(process),
            }) as Box<dyn Instance>))
        })
    }
}
