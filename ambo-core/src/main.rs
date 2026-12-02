use ambo_core::{metadata, rules::{Config, first_match}, scanner};
use std::{collections::BTreeSet, env, fs, io, path::PathBuf, time::Duration};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.len() != 2 || args[0] != "--dry-run" {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "usage: ambo-core --dry-run CONFIG.toml").into());
    }
    let mut config: Config = toml::from_str(&fs::read_to_string(&args[1])?)?;
    for rule in &mut config.rules {
        if rule.enabled {
            rule.source = rule.source.canonicalize()?;
            rule.destination = rule.destination.canonicalize()?;
            if !rule.source.is_dir() || !rule.destination.is_dir() {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, "source and destination must be directories").into());
            }
        }
    }
    let sources: BTreeSet<PathBuf> = config.rules.iter().filter(|r| r.enabled).map(|r| r.source.clone()).collect();
    let destinations: BTreeSet<_> = config.rules.iter().filter(|r| r.enabled).map(|r| r.destination.clone()).collect();
    if !sources.is_disjoint(&destinations) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "a destination must not also be a watched source").into());
    }
    for source in sources {
        for path in scanner::candidates(&source, Duration::from_secs(60))? {
            match metadata::origin_host(&path) {
                Ok(host) => if let Some(rule) = first_match(&config.rules, &path, host.as_deref()) {
                    println!("PREVIEW {:?} -> {:?} (host={:?}, conflict={:?})", path, rule.destination, host, rule.conflict);
                },
                Err(error) => eprintln!("SKIP {:?}: {}", path, error),
            }
        }
    }
    Ok(())
}
