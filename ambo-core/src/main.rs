use ambo_core::{history::History, metadata, mover::{move_file, MoveOutcome}, rules::{Config, first_match}, scanner};
use std::{collections::{BTreeSet, HashMap}, env, fs, io, path::{Path, PathBuf}, os::fd::AsRawFd, thread, time::{Duration, Instant}};

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn process(config: &Config, paths: &[PathBuf], history: Option<&History>, tracker: Option<&scanner::StabilityTracker>, retry: &mut HashMap<PathBuf, Instant>) -> Result<(), Box<dyn std::error::Error>> {
    retry.retain(|p, _| paths.contains(p));
    for path in paths {
        if !config.rules.iter().any(|r| r.source == path.parent().unwrap_or(Path::new("")) && r.extension_matches(path)) { continue; }
        if retry.get(path).is_some_and(|t| t.elapsed() < Duration::from_secs(30)) { continue; }
        retry.insert(path.clone(), Instant::now());
        let Some(before) = fs::symlink_metadata(path).ok().filter(|m| m.is_file()) else { continue; };
        let stamp = scanner::Stamp::from_metadata(&before);
        match metadata::origin_host(path) {
            Ok(host) => if let Some(rule) = first_match(&config.rules, path, host.as_deref()) {
                if scanner::partial_exists(path) || tracker.is_some_and(|t| !t.still_stable(path))
                    || !fs::symlink_metadata(path).is_ok_and(|m| scanner::Stamp::from_metadata(&m) == stamp) { continue; }
                if let Some(db) = history {
                    let bytes = match fs::symlink_metadata(path) {
                        Ok(m) if m.is_file() => m.len(),
                        _ => continue,
                    };
                    let id = db.begin(path, Some(&rule.destination), host.as_deref(), bytes)?;
                    if scanner::partial_exists(path) || tracker.is_some_and(|t| !t.still_stable(path))
                        || !fs::symlink_metadata(path).is_ok_and(|m| scanner::Stamp::from_metadata(&m) == stamp) {
                        db.finish(id, "skipped", None, Some("source changed"))?;
                        continue;
                    }
                    match move_file(path, &rule.destination, rule.conflict) {
                        Ok(MoveOutcome::Moved(target)) => {
                            db.finish(id, "moved", Some(&target), None)?;
                            println!("MOVED {:?} -> {:?}", path, target);
                        }
                        Ok(MoveOutcome::Skipped) => {
                            db.finish(id, "skipped", None, Some("conflict or same directory"))?;
                            println!("SKIP {:?}: conflict or same directory", path);
                        }
                        Err(error) => {
                            db.finish(id, "error", None, Some(&error.to_string()))?;
                            eprintln!("MOVE ERROR {:?}: {}", path, error);
                        }
                    }
                } else {
                    println!("PREVIEW {:?} -> {:?} (host={:?}, conflict={:?})", path, rule.destination, host, rule.conflict);
                }
            },
            Err(error) => {
                if let Some(db) = history {
                    let id = db.begin(path, None, None, 0)?;
                    db.finish(id, "error", None, Some(&error.to_string()))?;
                }
                eprintln!("SKIP {:?}: {}", path, error);
            },
        }
    }
    Ok(())
}

fn scan(source: &Path, min_age: Duration) -> io::Result<Vec<PathBuf>> {
    scanner::candidates(source, min_age)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let (watch, live, interval) = match args.as_slice() {
        [mode, _] if mode == "--dry-run" => (false, false, Duration::from_secs(30)),
        [mode, _] if mode == "--watch-dry-run" || mode == "--watch-live" => (true, mode == "--watch-live", Duration::from_secs(30)),
        [mode, _, seconds] if mode == "--watch-dry-run" || mode == "--watch-live" => {
            let seconds = seconds.to_str().and_then(|s| s.parse::<u64>().ok())
                .filter(|&s| (1..=86400).contains(&s))
                .ok_or_else(|| invalid("scan interval must be 1..86400 seconds"))?;
            (true, mode == "--watch-live", Duration::from_secs(seconds))
        },
        _ => return Err(invalid("usage: ambo-core --dry-run CONFIG.toml | --watch-dry-run CONFIG.toml [SECONDS] | --watch-live CONFIG.toml [SECONDS]").into()),
    };
    let config_path = PathBuf::from(&args[1]).canonicalize()?;
    let mut config: Config = toml::from_str(&fs::read_to_string(&config_path)?)?;
    let interval = if args.len() == 3 { interval } else { Duration::from_secs(config.interval_seconds.unwrap_or(interval.as_secs())) };
    let stable = Duration::from_secs(config.stable_seconds.unwrap_or(interval.as_secs()));
    let min_age = Duration::from_secs(config.min_age_seconds.unwrap_or(60));
    if interval.is_zero() || interval.as_secs() > 86400 || stable.is_zero() || stable.as_secs() > 86400 {
        return Err(invalid("invalid scan or stability interval").into());
    }
    let mut retry = HashMap::new();
    for rule in &mut config.rules {
        if rule.enabled {
            rule.source = rule.source.canonicalize()?;
            if fs::symlink_metadata(&rule.destination).is_ok_and(|m| m.is_symlink()) {
                return Err(invalid("destination is a symlink").into());
            }
            rule.destination = rule.destination.canonicalize()?;
            if !rule.source.is_dir() || !rule.destination.is_dir() {
                return Err(invalid("source and destination must be directories").into());
            }
        }
    }
    let sources: BTreeSet<PathBuf> = config.rules.iter().filter(|r| r.enabled).map(|r| r.source.clone()).collect();
    let destinations: BTreeSet<_> = config.rules.iter().filter(|r| r.enabled).map(|r| r.destination.clone()).collect();
    if !sources.is_disjoint(&destinations) {
        return Err(invalid("a destination must not also be a watched source").into());
    }
    if !watch {
        for source in sources {
            process(&config, &scan(&source, min_age)?, None, None, &mut retry)?;
        }
        return Ok(());
    }

    // Stage 2 deliberately exercises one shared input directory. The rule
    // model remains capable of supporting multiple inputs in a later stage.
    if sources.len() != 1 {
        return Err(invalid("watch requires exactly one enabled source directory").into());
    }
    let source = sources.iter().next().unwrap();
    let mut tracker = scanner::StabilityTracker::default();
    // Hold a nonblocking advisory lock on the directory for the lifetime of
    // this live instance. This excludes other AMBO live instances on this
    // source, not unrelated download managers such as AyoDownload.
    let _source_lock = if live {
        let handle = fs::File::open(source)?;
        if unsafe { libc::flock(handle.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            return Err(io::Error::last_os_error().into());
        }
        Some(handle)
    } else { None };
    // Sidecar beside the configuration, never inside a watched directory.
    let history = if live {
        let db_path = config_path.with_extension("history.sqlite3");
        if db_path.parent() == Some(source.as_path()) {
            return Err(invalid("history database must be outside watched directory").into());
        }
        Some(History::open(&db_path)?)
    } else { None };
    println!("WATCH {} {:?}; interval={}s", if live { "LIVE (moves enabled)" } else { "PREVIEW (no moves)" }, source, interval.as_secs());
    loop {
        match scan(source, min_age) {
            Ok(paths) => {
                let ready = tracker.observe(&paths, Instant::now(), stable);
                println!("SCAN candidates={} stable={}", paths.len(), ready.len());
                process(&config, &ready, history.as_ref(), Some(&tracker), &mut retry)?;
            }
            Err(error) => {
                // A failed observation breaks the sequence of successful scans.
                tracker = scanner::StabilityTracker::default();
                retry.clear();
                eprintln!("SCAN ERROR {:?}: {}", source, error);
            }
        }
        thread::sleep(interval);
    }
}
