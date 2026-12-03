use ambo_core::{metadata, mover::{move_file, MoveOutcome}, rules::{Config, first_match}, scanner};
use std::{collections::BTreeSet, env, fs, io, path::{Path, PathBuf}, os::fd::AsRawFd, thread, time::{Duration, Instant}};

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn process(config: &Config, paths: &[PathBuf], live: bool) {
    for path in paths {
        match metadata::origin_host(path) {
            Ok(host) => if let Some(rule) = first_match(&config.rules, path, host.as_deref()) {
                if live {
                    match move_file(path, &rule.destination, rule.conflict) {
                        Ok(MoveOutcome::Moved(target)) => println!("MOVED {:?} -> {:?}", path, target),
                        Ok(MoveOutcome::Skipped) => println!("SKIP {:?}: conflict or same directory", path),
                        Err(error) => eprintln!("MOVE ERROR {:?}: {}", path, error),
                    }
                } else {
                    println!("PREVIEW {:?} -> {:?} (host={:?}, conflict={:?})", path, rule.destination, host, rule.conflict);
                }
            },
            Err(error) => eprintln!("SKIP {:?}: {}", path, error),
        }
    }
}

fn scan(source: &Path) -> io::Result<Vec<PathBuf>> {
    scanner::candidates(source, Duration::from_secs(60))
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
    let mut config: Config = toml::from_str(&fs::read_to_string(&args[1])?)?;
    for rule in &mut config.rules {
        if rule.enabled {
            rule.source = rule.source.canonicalize()?;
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
            process(&config, &scan(&source)?, false);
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
    println!("WATCH {} {:?}; interval={}s", if live { "LIVE (moves enabled)" } else { "PREVIEW (no moves)" }, source, interval.as_secs());
    loop {
        match scan(source) {
            Ok(paths) => {
                let ready = tracker.observe(&paths, Instant::now(), interval);
                println!("SCAN candidates={} stable={}", paths.len(), ready.len());
                process(&config, &ready, live);
            }
            Err(error) => {
                // A failed observation breaks the sequence of successful scans.
                tracker = scanner::StabilityTracker::default();
                eprintln!("SCAN ERROR {:?}: {}", source, error);
            }
        }
        thread::sleep(interval);
    }
}
