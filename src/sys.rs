#![allow(unsafe_code)]

use std::io;
use std::os::fd::{AsRawFd, BorrowedFd, RawFd};

pub(crate) fn dup2(src: BorrowedFd<'_>, dst: RawFd) -> io::Result<()> {
    loop {
        // SAFETY: src is a live descriptor; dup2 only replaces dst.
        if unsafe { libc::dup2(src.as_raw_fd(), dst) } >= 0 {
            return Ok(());
        }
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
}
