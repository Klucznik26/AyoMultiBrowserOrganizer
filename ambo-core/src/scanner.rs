use std::{fs, io, path::{Path, PathBuf}, time::{Duration, SystemTime}};

/// Conservative first-pass filter. Age alone cannot prove a download finished.
/// The CLI only previews candidates; a later daemon must check stability across scans.
pub fn candidates(directory: &Path, min_age: Duration) -> io::Result<Vec<PathBuf>> {
    let mut result = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let name = entry.file_name();
        let lower = name.to_string_lossy().to_ascii_lowercase();
        if lower.starts_with('.') || [".part", ".crdownload", ".download", ".tmp", ".partial"].iter().any(|s| lower.ends_with(s)) { continue; }
        if !entry.file_type()?.is_file() { continue; }
        let meta = fs::symlink_metadata(entry.path())?;
        if !meta.is_file() || meta.len() == 0 { continue; }
        let age = SystemTime::now().duration_since(meta.modified()?).unwrap_or_default();
        if age >= min_age { result.push(entry.path()); }
    }
    result.sort();
    Ok(result)
}


// Compare observations across scans, not just file age. A stable observation
// is a conservative heuristic, not a guarantee that no writer is active.
use std::{collections::{HashMap, HashSet}, os::unix::fs::MetadataExt, time::Instant};

#[derive(Debug, PartialEq, Eq)]
struct Stamp {
    dev: u64,
    ino: u64,
    len: u64,
    mtime: i64,
    mtime_nsec: i64,
    ctime: i64,
    ctime_nsec: i64,
}

impl Stamp {
    fn from_metadata(m: &fs::Metadata) -> Self {
        Self { dev: m.dev(), ino: m.ino(), len: m.len(), mtime: m.mtime(),
            mtime_nsec: m.mtime_nsec(), ctime: m.ctime(), ctime_nsec: m.ctime_nsec() }
    }
}

#[derive(Default)]
pub struct StabilityTracker {
    observations: HashMap<PathBuf, (Stamp, Instant)>,
}

impl StabilityTracker {
    /// Call once per complete scan of all watched directories.
    pub fn observe(&mut self, paths: &[PathBuf], now: Instant, stable_for: Duration) -> Vec<PathBuf> {
        let mut seen = HashSet::new();
        let mut ready = Vec::new();
        for path in paths {
            if !seen.insert(path.clone()) { continue; }
            let Ok(meta) = fs::symlink_metadata(path) else {
                self.observations.remove(path);
                continue;
            };
            if !meta.is_file() || meta.len() == 0 {
                self.observations.remove(path);
                continue;
            }
            let stamp = Stamp::from_metadata(&meta);
            match self.observations.get_mut(path) {
                Some((previous, since)) if *previous == stamp => {
                    if now.saturating_duration_since(*since) >= stable_for {
                        ready.push(path.clone());
                    }
                }
                _ => { self.observations.insert(path.clone(), (stamp, now)); }
            }
        }
        self.observations.retain(|path, _| seen.contains(path));
        ready
    }
}

#[cfg(test)]
mod stability_tests {
    use super::*;
    #[test]
    fn stable_then_changed_then_removed() {
        let dir = std::env::temp_dir().join(format!("ambo-stability-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        struct Cleanup(PathBuf);
        impl Drop for Cleanup { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
        let _cleanup = Cleanup(dir.clone());
        let path = dir.join("test.png");
        fs::write(&path, b"first").unwrap();
        let paths = vec![path.clone()];
        let mut tracker = StabilityTracker::default();
        let now = Instant::now();
        let wait = Duration::from_secs(6);
        assert!(tracker.observe(&paths, now, wait).is_empty());
        assert!(tracker.observe(&paths, now + Duration::from_secs(5), wait).is_empty());
        assert_eq!(tracker.observe(&paths, now + wait, wait), paths);
        fs::write(&path, b"longer data").unwrap();
        assert!(tracker.observe(&paths, now + wait * 2, wait).is_empty());
        assert_eq!(tracker.observe(&paths, now + wait * 3, wait), paths);
        tracker.observe(&[], now + wait * 4, wait);
        assert!(tracker.observe(&paths, now + wait * 5, wait).is_empty());
    }
}
