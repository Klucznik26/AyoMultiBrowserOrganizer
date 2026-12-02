# AMBO Core — stage 1

Independent Rust library and preview CLI. No GUI or systemd integration yet.
Existing AyoDownload stays active. Do not run a second live sorting service.

Use cargo test -p ambo-core and cargo run -p ambo-core -- --dry-run /path/to/config.toml.

Example config (replace paths with existing directories):

```toml
[[rules]]
enabled = true
domain = "chatgpt.com"
extensions = ["png", "jpg", "webp"]
source = "/home/user/Downloads"
destination = "/home/user/Pictures/Ayo"
conflict = "rename"
```

Rules are first-match in TOML order. Domain matching is exact or subdomain;
* explicitly allows any/unknown origin. Metadata comes from user.xdg.origin.url
and user.xdg.referrer.url including blob:http(s) URLs; actual browser coverage
must be tested. The CLI is read-only and uses a 60-second minimum file age,
which is not proof of completion. It skips common temporary names, symlinks
and empty files. Destination directories must already exist.

The separate mover library uses Linux renameat2(RENAME_NOREPLACE) and
supports skip or numbered rename. It does not overwrite; EXDEV and
unsupported filesystems return errors with source retained. Same-filesystem
rename preserves inode metadata. No live CLI move is exposed yet.
Paths must be trusted user directories; concurrent source replacement is
not handled. Next: multi-scan stability, cross-device copy with durable
publication and recovery, history/undo, daemon, then GUI integration.
Tests added but not yet verified by a local Rust build.
