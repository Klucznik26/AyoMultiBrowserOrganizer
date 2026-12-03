use ambo_core::{metadata, mover::{move_file, MoveOutcome}, rules::{Config, first_match}, scanner::{candidates, StabilityTracker}};
use std::{fs, path::PathBuf, sync::atomic::{AtomicU64, Ordering}, time::{Duration, Instant}};

static NEXT: AtomicU64 = AtomicU64::new(0);
struct Sandbox(PathBuf);
impl Sandbox {
    fn new() -> Self {
        loop {
            let path = std::env::temp_dir().join(format!("ambo-flow-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path.canonicalize().unwrap()),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("{e}"),
            }
        }
    }
}
impl Drop for Sandbox {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

#[test]
fn shared_source_multiple_destinations() {
    let t = Sandbox::new();
    let source = t.0.join("downloads");
    let images = t.0.join("ayo");
    let archives = t.0.join("github");
    for dir in [&source, &images, &archives] { fs::create_dir(dir).unwrap(); }
    let config: Config = toml::from_str(&format!(r#"
[[rules]]
enabled = true
domain = "chatgpt.com"
extensions = ["png"]
source = "{}"
destination = "{}"
conflict = "rename"

[[rules]]
enabled = true
domain = "github.com"
extensions = ["zip"]
source = "{}"
destination = "{}"
conflict = "skip"
"#, source.display(), images.display(), source.display(), archives.display())).unwrap();
    let fixtures = [
        ("image.PNG", "blob:https://chatgpt.com/id", b"new image".as_slice()),
        ("source.zip", "https://github.com/project", b"archive".as_slice()),
        ("unmatched.png", "https://example.org/a", b"other".as_slice()),
        ("pending.zip.crdownload", "https://github.com/project", b"partial".as_slice()),
        ("wrong.txt", "https://github.com/project", b"text".as_slice()),
    ];
    for (name, url, bytes) in fixtures {
        let path = source.join(name);
        fs::write(&path, bytes).unwrap();
        xattr::set(&path, "user.xdg.origin.url", url.as_bytes()).expect("test directory must support user xattrs");
    }
    fs::write(images.join("image.PNG"), b"existing image").unwrap();
    let now = Instant::now();
    let interval = Duration::from_secs(30);
    let mut tracker = StabilityTracker::default();
    let initial = candidates(&source, Duration::ZERO).unwrap();
    assert_eq!(initial.len(), 4);
    assert!(tracker.observe(&initial, now, interval).is_empty());
    let stable = tracker.observe(&candidates(&source, Duration::ZERO).unwrap(), now + interval, interval);
    assert_eq!(stable.len(), 4);
    let mut moves = 0;
    for path in stable {
        let host = metadata::origin_host(&path).unwrap();
        if let Some(rule) = first_match(&config.rules, &path, host.as_deref()) {
            assert!(matches!(move_file(&path, &rule.destination, rule.conflict).unwrap(), MoveOutcome::Moved(_)));
            moves += 1;
        }
    }
    assert_eq!(moves, 2);
    assert_eq!(fs::read(images.join("image.PNG")).unwrap(), b"existing image");
    assert_eq!(fs::read(images.join("image (1).PNG")).unwrap(), b"new image");
    assert_eq!(fs::read(archives.join("source.zip")).unwrap(), b"archive");
    assert!(!source.join("image.PNG").exists());
    assert!(!source.join("source.zip").exists());
    for name in ["unmatched.png", "pending.zip.crdownload", "wrong.txt"] {
        assert!(source.join(name).is_file());
    }
}
