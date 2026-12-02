use crate::rules::Conflict;
use std::{ffi::CString, fs, io, os::unix::ffi::OsStrExt, path::{Path, PathBuf}};

#[derive(Debug, PartialEq, Eq)]
pub enum MoveOutcome { Moved(PathBuf), Skipped }

/// Same-filesystem atomic no-overwrite rename. Cross-device moves are deliberately
/// rejected until verified copy, metadata preservation and recovery are implemented.
/// Intended for trusted user directories with no concurrent path manipulation.
pub fn move_file(source: &Path, destination: &Path, conflict: Conflict) -> io::Result<MoveOutcome> {
    if !fs::symlink_metadata(source)?.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "source is not a regular file"));
    }
    let directory = destination.canonicalize()?;
    if !directory.is_dir() { return Err(io::Error::new(io::ErrorKind::InvalidInput, "destination is not a directory")); }
    if source.parent().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "missing parent"))?.canonicalize()? == directory {
        return Ok(MoveOutcome::Skipped);
    }
    let name = source.file_name().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "missing file name"))?;
    let src = cpath(source)?;
    for index in 0..10_000 {
        let target = if index == 0 { directory.join(name) } else {
            let mut n = source.file_stem().unwrap_or(name).to_os_string();
            n.push(format!(" ({index})"));
            if let Some(ext) = source.extension() { n.push("."); n.push(ext); }
            directory.join(n)
        };
        let dst = cpath(&target)?;
        // RENAME_NOREPLACE prevents a concurrent destination creation from being overwritten.
        let rc = unsafe { libc::renameat2(libc::AT_FDCWD, src.as_ptr(), libc::AT_FDCWD, dst.as_ptr(), libc::RENAME_NOREPLACE) };
        if rc == 0 { return Ok(MoveOutcome::Moved(target)); }
        let error = io::Error::last_os_error();
        if error.kind() != io::ErrorKind::AlreadyExists { return Err(error); }
        if conflict == Conflict::Skip { return Ok(MoveOutcome::Skipped); }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "rename limit reached"))
}

fn cpath(path: &Path) -> io::Result<CString> {
    CString::new(path.as_os_str().as_bytes()).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "NUL in path"))
}
