# AIO GL

A lightweight native desktop foundation for All In One Game Launcher. Phase 0 provides navigation, empty states and local preferences. Library, Downloads and Activity contain placeholders only.

## Build

Install a stable Rust toolchain with [rustup](https://rustup.rs/). On Windows, install Visual Studio Build Tools with the Desktop development with C++ workload and Windows SDK. Run the following commands from the project directory.

~~~text
cargo run --locked
cargo build --release --locked
~~~

The release executable is `target/release/aio-gl.exe` on Windows. The debug executable is `target/debug/aio-gl.exe`.

## Dependencies

The only direct dependency is eframe 0.31, with its egui re-export, default fonts and the OpenGL glow renderer. X11 and Wayland support are enabled for Linux builds. Cargo.lock records the resolved dependency versions. Settings use Rust's standard library and a small key-value file.

## Structure

- `src/main.rs` initializes the native window.
- `src/app.rs` owns application state and the main layout.
- `src/navigation.rs` defines pages, sidebar navigation and vector icons.
- `src/pages/` contains the empty states, settings and About views.
- `src/settings.rs` loads and saves preferences.
- `src/theme.rs` defines the dark and light palettes and egui styling.

## Preferences

Changes are saved automatically to `%LOCALAPPDATA%\AioGl\settings.ini` on Windows. On Linux, the app uses `$XDG_CONFIG_HOME/AioGl/settings.ini` when that variable is set. Dark mode is the default. Settings control theme, sidebar density, animations, startup page restoration and exit confirmation.

## Scope

There is no game detection, launching, importing, database, downloading or external integration. All collection and history views are visual placeholders.

## UI direction

Library remains an empty state. Future game cards should reserve space for a prominent Play action, an options menu, and compact metadata such as playtime. These controls have no functionality in v0.3.0.

Downloads is reserved for active transfers, with name, progress, speed and status. No download history is stored. Activity remains minimal until its purpose is defined.

Run `cargo test --locked` to check palette text contrast.
