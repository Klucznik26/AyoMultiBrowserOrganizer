# AMBO 0.1 Alpha — agreed scope

Build the full visual interface first, then connect features progressively.
Keep the scope fixed until the agreed features are completed.

- Overview: service status, Start/Stop, file count and total bytes moved,
  animated statistics and latest operations.
- Rules: add/edit/delete, enable/disable, order, test without moving files,
  domain and extension matching, source/destination paths, rename or skip
  on conflicts (never overwrite existing files).
- Paths: watched folders and destination folders, graphical directory picker.
- History: successful moves and errors; safe undo; file counts and byte totals
  for today, 7 days, 30 days, all time and per rule.
- Settings: user-session autostart, configurable scan interval (default 30 s),
  Polish/English/Ukrainian language selection, import/export, optional notifications.
- About: version, author, license, GitHub.

Architecture: Rust core and independent user-session systemd daemon without
GUI dependencies; separate Rust/Slint configurator; TOML configuration;
SQLite history. Closing the window must not stop sorting. No elevated
privileges needed for normal use. Keep the existing AyoDownload running
until AMBO's engine has been implemented and verified.

Visual design: Amber & Gold, Amber Orbit hover effect, motion on interaction.
No extra functions beyond the agreed scope for now.

Current state: visual prototype only; example data are not actual history.
The existing Python prototype is not changed by this GUI.

## Technology constraint

Keep AMBO a native Rust + Slint desktop application. Do not introduce JavaScript, HTML/CSS-based UI, WebView or an embedded browser engine. Use Slint for animations and controls, SVG for vector artwork, and Rust for application logic.
