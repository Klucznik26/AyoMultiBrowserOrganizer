use crate::rules::Conflict;
use std::{ffi::CString, fs, io, os::unix::{ffi::OsStrExt, fs::{MetadataExt, OpenOptionsExt, PermissionsExt}}, io::{Read, Seek, SeekFrom}, sync::atomic::{AtomicU64, Ordering}, path::{Path, PathBuf}};

#[derive(Debug, PartialEq, Eq)]
pub enum MoveOutcome { Moved(PathBuf), Skipped }

/// Atomic no-overwrite rename, or verified cross-device copy for trusted directories.
/// Interrupted copies may leave hidden staging files or duplicate complete files.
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
    let mut staged = None;
    for index in 0..10_000 {
        let target = if index == 0 { directory.join(name) } else {
            let mut n = source.file_stem().unwrap_or(name).to_os_string();
            n.push(format!(" ({index})"));
            if let Some(ext) = source.extension() { n.push("."); n.push(ext); }
            directory.join(n)
        };
        let dst = cpath(&target)?;
        // RENAME_NOREPLACE prevents a concurrent destination creation from being overwritten.
        if let Some(copy) = staged.as_ref() {
            match publish_copy(copy, source, &target) {
                Ok(()) => return Ok(MoveOutcome::Moved(target)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                    if conflict == Conflict::Skip { return Ok(MoveOutcome::Skipped); }
                    continue;
                }
                Err(e) => return Err(e),
            }
        }
        let rc = unsafe { libc::renameat2(libc::AT_FDCWD, src.as_ptr(), libc::AT_FDCWD, dst.as_ptr(), libc::RENAME_NOREPLACE) };
        if rc == 0 { return Ok(MoveOutcome::Moved(target)); }
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(libc::EXDEV) {
            let copy = stage_copy(source, &directory)?;
            match publish_copy(&copy, source, &target) {
                Ok(()) => return Ok(MoveOutcome::Moved(target)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                    if conflict == Conflict::Skip { return Ok(MoveOutcome::Skipped); }
                    staged = Some(copy);
                    continue;
                }
                Err(e) => return Err(e),
            }
        }
        if error.kind() != io::ErrorKind::AlreadyExists { return Err(error); }
        if conflict == Conflict::Skip { return Ok(MoveOutcome::Skipped); }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "rename limit reached"))
}

fn cpath(path: &Path) -> io::Result<CString> {
    CString::new(path.as_os_str().as_bytes()).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "NUL in path"))
}


static NEXT_STAGE: AtomicU64 = AtomicU64::new(0);
struct Staged {
    path: PathBuf,
    source_meta: fs::Metadata,
}
impl Drop for Staged {
    fn drop(&mut self) { let _ = fs::remove_file(&self.path); }
}
fn unchanged(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    a.dev() == b.dev() && a.ino() == b.ino() && a.len() == b.len()
        && a.mtime() == b.mtime() && a.mtime_nsec() == b.mtime_nsec()
        && a.ctime() == b.ctime() && a.ctime_nsec() == b.ctime_nsec()
}
fn changed() -> io::Error { io::Error::other("source changed during cross-device move") }
fn stage_copy(source: &Path, directory: &Path) -> io::Result<Staged> {
    let mut input = fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(source)?;
    let meta = input.metadata()?;
    if !meta.is_file() || !unchanged(&meta, &fs::symlink_metadata(source)?) { return Err(changed()); }
    let (path, mut output) = loop {
        let path = directory.join(format!(".ambo-copy-{}-{}", std::process::id(), NEXT_STAGE.fetch_add(1, Ordering::Relaxed)));
        match fs::OpenOptions::new().read(true).write(true).create_new(true).mode(0o600).open(&path) {
            Ok(file) => break (path, file),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    };
    let staged = Staged { path, source_meta: meta };
    // Bound the copy to the original length; an actively growing file must not
    // cause an unbounded copy.
    let count = io::copy(&mut (&mut input).take(staged.source_meta.len()), &mut output)?;
    if count != staged.source_meta.len() { return Err(changed()); }
    input.seek(SeekFrom::Start(0))?;
    output.seek(SeekFrom::Start(0))?;
    let mut a = [0u8; 65536];
    let mut b = [0u8; 65536];
    let mut left = count;
    while left > 0 {
        let n = left.min(a.len() as u64) as usize;
        input.read_exact(&mut a[..n])?;
        output.read_exact(&mut b[..n])?;
        if a[..n] != b[..n] { return Err(io::Error::other("copy verification failed")); }
        left -= n as u64;
    }
    if !unchanged(&staged.source_meta, &input.metadata()?) { return Err(changed()); }
    // Preserve user metadata. If preservation fails, keep the source.
    for name in xattr::list(source)? {
        if name.as_bytes().starts_with(b"user.") {
            let value = xattr::get(source, &name)?.ok_or_else(changed)?;
            xattr::set(&staged.path, &name, &value)?;
        }
    }
    output.set_permissions(fs::Permissions::from_mode(staged.source_meta.mode() & 0o777))?;
    output.set_times(fs::FileTimes::new().set_accessed(staged.source_meta.accessed()?).set_modified(staged.source_meta.modified()?))?;
    output.sync_all()?;
    if !unchanged(&staged.source_meta, &fs::symlink_metadata(source)?) { return Err(changed()); }
    Ok(staged)
}
fn publish_copy(copy: &Staged, source: &Path, target: &Path) -> io::Result<()> {
    if !unchanged(&copy.source_meta, &fs::symlink_metadata(source)?) { return Err(changed()); }
    let src = cpath(&copy.path)?;
    let dst = cpath(target)?;
    let rc = unsafe { libc::renameat2(libc::AT_FDCWD, src.as_ptr(), libc::AT_FDCWD, dst.as_ptr(), libc::RENAME_NOREPLACE) };
    if rc != 0 { return Err(io::Error::last_os_error()); }
    // Once published, never remove the destination on error. Keep both copies
    // if directory sync or source validation fails.
    fs::File::open(target.parent().ok_or_else(|| io::Error::other("missing target parent"))?)?.sync_all()?;
    if !unchanged(&copy.source_meta, &fs::symlink_metadata(source)?) { return Err(changed()); }
    fs::remove_file(source)?;
    fs::File::open(source.parent().ok_or_else(|| io::Error::other("missing source parent"))?)?.sync_all()?;
    Ok(())
}
