use std::{fs, path::PathBuf, process::{Child, Command, Stdio}, time::{Duration, Instant}, thread, sync::atomic::{AtomicU64, Ordering}};
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Sandbox(PathBuf);
impl Drop for Sandbox { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
struct Running(Child);
impl Drop for Running { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } }

#[test]
fn live_watch_moves_and_excludes_second_instance() {
    let dir = loop {
        let p = std::env::temp_dir().join(format!("ambo-cli-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        match fs::create_dir(&p) {
            Ok(()) => break Sandbox(p),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => panic!("{e}"),
        }
    };
    let src = dir.0.join("downloads");
    let dst = dir.0.join("images");
    fs::create_dir(&src).unwrap();
    fs::create_dir(&dst).unwrap();
    let config = dir.0.join("config.toml");
    fs::write(&config, format!("[[rules]]\nenabled = true\ndomain = \"chatgpt.com\"\nextensions = [\"png\"]\nsource = {:?}\ndestination = {:?}\nconflict = \"rename\"\n", src, dst)).unwrap();
    let file = src.join("image.png");
    fs::write(&file, b"test content").unwrap();
    xattr::set(&file, "user.xdg.origin.url", b"https://chatgpt.com/test").unwrap();
    fs::File::options().write(true).open(&file).unwrap().set_times(
        fs::FileTimes::new().set_modified(std::time::SystemTime::now() - Duration::from_secs(120))
    ).unwrap();
    let exe = env!("CARGO_BIN_EXE_ambo-core");
    let preview = Command::new(exe).arg("--dry-run").arg(&config).output().unwrap();
    assert!(preview.status.success());
    assert!(String::from_utf8_lossy(&preview.stdout).contains("PREVIEW"));
    assert!(file.exists());
    assert!(!dst.join("image.png").exists());
    let db_path = config.with_extension("history.sqlite3");
    assert!(!db_path.exists(), "preview must not create history");
    let mut child = Running(Command::new(exe).arg("--watch-live").arg(&config).arg("1")
        .stdout(Stdio::null()).stderr(Stdio::inherit()).spawn().unwrap());
    let deadline = Instant::now() + Duration::from_secs(15);
    while !dst.join("image.png").exists() {
        assert!(child.0.try_wait().unwrap().is_none(), "watch exited unexpectedly");
        assert!(Instant::now() < deadline, "watch did not move fixture");
        thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(fs::read(dst.join("image.png")).unwrap(), b"test content");
    assert!(!file.exists());
    // The move is visible before the SQLite transaction necessarily commits.
    let deadline = Instant::now() + Duration::from_secs(5);
    let db = rusqlite::Connection::open_with_flags(&db_path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    db.busy_timeout(Duration::from_secs(2)).unwrap();
    let row: (Vec<u8>, Vec<u8>, String, i64, String) = loop {
        use rusqlite::OptionalExtension;
        if let Some(row) = db.query_row("SELECT source,destination,domain,bytes,status FROM operations WHERE status='moved'", [],
            |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).optional().unwrap() {
            break row;
        }
        assert!(Instant::now() < deadline, "history was not finalized");
        thread::sleep(Duration::from_millis(50));
    };
    use std::os::unix::ffi::OsStrExt;
    assert_eq!(row.0, file.canonicalize().unwrap_or_else(|_| src.canonicalize().unwrap().join("image.png")).as_os_str().as_bytes());
    assert_eq!(row.1, dst.canonicalize().unwrap().join("image.png").as_os_str().as_bytes());
    assert_eq!(row.2, "chatgpt.com");
    assert_eq!(row.3, 12);
    assert_eq!(row.4, "moved");
    let count: i64 = db.query_row("SELECT COUNT(*) FROM operations", [], |r| r.get(0)).unwrap();
    assert_eq!(count, 1);
    let mut second = Running(Command::new(exe).arg("--watch-live").arg(&config).arg("1")
        .stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap());
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(status) = second.0.try_wait().unwrap() {
            assert!(!status.success(), "second instance accepted");
            break;
        }
        assert!(Instant::now() < deadline, "second instance did not reject lock");
        thread::sleep(Duration::from_millis(50));
    }
}
