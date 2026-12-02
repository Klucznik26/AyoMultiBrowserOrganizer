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
