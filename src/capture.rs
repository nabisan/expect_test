use std::fs::{self, File, OpenOptions};
use std::io::{self, Seek, Write};
use std::ops::Range;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::fs::FileExt;
use std::process;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::sys;

#[derive(Debug)]
pub(crate) struct Capture {
    tmp: File,
    out: OwnedFd,
    err: OwnedFd,
}

impl Capture {
    pub(crate) fn new() -> io::Result<Capture> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let path = std::env::temp_dir().join(format!("expect_test.{}.{nanos}", process::id()));
        let tmp = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)?;
        fs::remove_file(&path)?;
        Ok(Capture {
            tmp,
            out: io::stdout().as_fd().try_clone_to_owned()?,
            err: io::stderr().as_fd().try_clone_to_owned()?,
        })
    }

    pub(crate) fn file(&self) -> io::Result<File> {
        self.tmp.try_clone()
    }

    pub(crate) fn begin(&self) -> io::Result<u64> {
        flush()?;
        sys::dup2(self.tmp.as_fd(), 1)?;
        sys::dup2(self.tmp.as_fd(), 2)?;
        pos(&self.tmp)
    }

    pub(crate) fn end(&self) -> io::Result<u64> {
        flush()?;
        let end = pos(&self.tmp)?;
        sys::dup2(self.out.as_fd(), 1)?;
        sys::dup2(self.err.as_fd(), 2)?;
        Ok(end)
    }

    pub(crate) fn read(&self, r: Range<u64>) -> io::Result<String> {
        read(&self.tmp, r)
    }
}

pub(crate) fn flush() -> io::Result<()> {
    io::stdout().flush()?;
    io::stderr().flush()
}

pub(crate) fn pos(tmp: &File) -> io::Result<u64> {
    let mut f = tmp;
    f.stream_position()
}

pub(crate) fn read(tmp: &File, r: Range<u64>) -> io::Result<String> {
    let len = usize::try_from(r.end - r.start).map_err(io::Error::other)?;
    let mut buf = vec![0; len];
    tmp.read_exact_at(&mut buf, r.start)?;
    Ok(match String::from_utf8(buf) {
        Ok(s) => s,
        Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
    })
}
