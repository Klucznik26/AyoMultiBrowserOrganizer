# AMBO — Ayo Multi-Browser Organizer

**A lightweight, browser-independent download organizer for Linux.**

Version: 0.1 Alpha  
Status: Early development  
Platform: Linux

## About AMBO

AMBO is a lightweight application designed to automatically organize downloaded files according to user-defined rules.

Instead of relying on browser extensions, AMBO operates at the operating system level, monitoring download directories and identifying the origin of downloaded files through available file metadata.

## Key features

- Automatic organization of downloaded files.
- Sorting by source domain and file extension.
- Configurable destination directories.
- Configurable scanning intervals.
- Support for GIO download metadata.
- Support for blob-based download URLs.
- Protection against accidental file overwriting.
- Background operation using systemd.
- No root privileges required.
- Low resource consumption.

## Architecture

AMBO consists of two independent components:

- **AMBO Core** — background file monitoring and sorting engine.
- **AMBO GUI** — graphical interface for configuration, rule management and service control (under development).

The background service can operate independently of the graphical interface.

## Example

AMBO can automatically organize downloads using rules such as:

| Source | File type | Destination |
|---|---|---|
| ChatGPT | Images | Downloads/Ayo |
| GitHub | Archives | Downloads/GitHub |
| Perchance | Images | Downloads/Perchance |
| Other websites | Any | Default download directory |

## Browser compatibility

AMBO is designed to work independently of browser extensions.

Compatibility depends on whether the browser provides supported download-origin metadata.

- Firefox — tested successfully on Fedora Linux.
- Chromium — planned testing.
- Google Chrome — planned testing.
- Brave — planned testing.
- Vivaldi — planned testing.
- Opera — planned testing.

## Development roadmap

- [x] Basic sorting engine
- [x] Download-origin detection
- [x] Blob URL support
- [x] Configurable sorting rules
- [x] Background systemd service
- [ ] Graphical user interface integration
- [ ] Multi-browser compatibility testing
- [ ] File organization history
- [ ] Event-driven monitoring using inotify
- [ ] System tray integration
- [ ] Multilingual interface
- [ ] Linux distribution packages

## Philosophy

Simple. Lightweight. Independent.

AMBO is designed to organize downloaded files without unnecessarily consuming system resources or interfering with the user's browsing experience.

## Author

Developed by Klucznik26 as part of the Ayo family of software projects.

## License

To be determined.

---

**AMBO — Your downloads, your rules.**
