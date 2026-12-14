//! The one place a service writes its lines (stderr in a program), shared by the start and the watch task.
//!
//! Pattern: Adapter - a shared `Write` behind a counted reference (the serving thread is the only user; a clone is the same log).

use std::cell::RefCell;
use std::fmt::Display;
use std::io::{self, Write};
use std::rc::Rc;

/// Pattern: Adapter - a log that can be handed to the start and to the watch task alike.
#[derive(Clone)]
pub(crate) struct Log(Rc<RefCell<Box<dyn Write>>>);

impl Log {
    pub(crate) fn new(out: impl Write + 'static) -> Self {
        Self(Rc::new(RefCell::new(Box::new(out))))
    }

    /// One line, `<program>: <text>`; a log that cannot be written to is not an error of the service.
    pub(crate) fn line(&self, program: &str, text: impl Display) {
        let _ = writeln!(self.0.borrow_mut(), "{program}: {text}");
    }
}

impl Write for Log {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.borrow_mut().flush()
    }
}
