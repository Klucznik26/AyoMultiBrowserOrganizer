# First graphics smoke test

Rust and Cargo are required. On Fedora, install the development packages for
Wayland, XKB, X11, XCB, EGL, Fontconfig and FreeType if missing.

From the repository root:

```sh
cargo run -p ambo-gui
```

This prototype only opens a window. Click Test UI to confirm interaction.
It does not read or move downloads, install a service, or affect AyoDownload.
The first build resolves dependencies and generates Cargo.lock; commit the
lockfile after a successful local build. The engine is not implemented yet.

Slint is pinned to 1.19.1 with Winit and FemtoVG. Review Slint licensing and
choose an AMBO license before distributing binaries.
