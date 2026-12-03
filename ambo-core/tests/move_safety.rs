use ambo_core::{mover::{move_file, MoveOutcome}, rules::Conflict};
use std::{fs, path::PathBuf, sync::atomic::{AtomicU64, Ordering}};
static COUNTER: AtomicU64 = AtomicU64::new(0);
struct Sandbox(PathBuf);
impl Sandbox {
    fn new() -> Self {
        loop {
            let p = std::env::temp_dir().join(format!("ambo-test-{}-{}", std::process::id(), COUNTER.fetch_add(1, Ordering::Relaxed)));
            match fs::create_dir(&p) {
                Ok(()) => return Self(p),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("{e}"),
            }
        }
    }
}
impl Drop for Sandbox { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

#[test]
fn no_overwrite_skip_and_rename() {
    let t = Sandbox::new();
    let dest = t.0.join("dest");
    fs::create_dir(&dest).unwrap();
    let src = t.0.join("image.png");
    fs::write(&src, b"new").unwrap();
    fs::write(dest.join("image.png"), b"old").unwrap();
    assert_eq!(move_file(&src, &dest, Conflict::Skip).unwrap(), MoveOutcome::Skipped);
    assert_eq!(fs::read(&src).unwrap(), b"new");
    assert_eq!(move_file(&src, &dest, Conflict::Rename).unwrap(), MoveOutcome::Moved(dest.join("image (1).png")));
    assert!(!src.exists());
    assert_eq!(fs::read(dest.join("image.png")).unwrap(), b"old");
    assert_eq!(fs::read(dest.join("image (1).png")).unwrap(), b"new");
}

#[test]
fn symlink_refused_and_missing_destination_preserves_source() {
    let t = Sandbox::new();
    let src = t.0.join("a");
    fs::write(&src, b"data").unwrap();
    let link = t.0.join("link");
    std::os::unix::fs::symlink(&src, &link).unwrap();
    assert!(move_file(&link, &t.0, Conflict::Skip).is_err());
    assert!(move_file(&src, &t.0.join("missing"), Conflict::Skip).is_err());
    assert_eq!(fs::read(src).unwrap(), b"data");
}


// Linux tmpfs is normally a different filesystem from the system temp dir.
// This test is explicitly ignored unless a writable distinct mount is available.
#[test]
#[ignore = "requires writable /dev/shm on a different filesystem"]
fn cross_device_skip_and_verified_rename() {
    use std::os::unix::fs::MetadataExt;
    let t = Sandbox::new();
    let dest = loop {
        let p = PathBuf::from("/dev/shm").join(format!("ambo-cross-{}-{}", std::process::id(), COUNTER.fetch_add(1, Ordering::Relaxed)));
        match fs::create_dir(&p) {
            Ok(()) => break Sandbox(p),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => panic!("{e}"),
        }
    };
    assert_ne!(fs::metadata(&t.0).unwrap().dev(), fs::metadata(&dest.0).unwrap().dev(), "test requires different devices");
    let src = t.0.join("file.png");
    fs::write(&src, b"source data").unwrap();
    fs::write(dest.0.join("file.png"), b"existing").unwrap();
    xattr::set(&src, "user.xdg.origin.url", b"https://chatgpt.com/test").unwrap();
    let before = fs::metadata(&src).unwrap();
    assert_eq!(move_file(&src, &dest.0, Conflict::Skip).unwrap(), MoveOutcome::Skipped);
    assert_eq!(fs::read(&src).unwrap(), b"source data");
    assert_eq!(fs::read(dest.0.join("file.png")).unwrap(), b"existing");
    assert_eq!(fs::read_dir(&dest.0).unwrap().count(), 1);
    let target = dest.0.join("file (1).png");
    assert_eq!(move_file(&src, &dest.0, Conflict::Rename).unwrap(), MoveOutcome::Moved(target.clone()));
    assert!(!src.exists());
    assert_eq!(fs::read(&target).unwrap(), b"source data");
    assert_eq!(fs::read(dest.0.join("file.png")).unwrap(), b"existing");
    assert_eq!(xattr::get(&target, "user.xdg.origin.url").unwrap().unwrap(), b"https://chatgpt.com/test");
    let after = fs::metadata(&target).unwrap();
    assert_eq!(before.mode() & 0o777, after.mode() & 0o777);
    assert_eq!(before.modified().unwrap(), after.modified().unwrap());
    assert_eq!(fs::read_dir(&dest.0).unwrap().count(), 2);
}
