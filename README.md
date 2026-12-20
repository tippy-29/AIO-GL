# AIO GL

AIO GL (All In One Game Launcher) is a lightweight native desktop game launcher built with Rust, egui, and eframe. It brings games from multiple platforms into one unified library without requiring a storefront, web interface, or unnecessary background services.

**Current version: v0.4.0 (pre-release)**

The Library is functional, with game discovery, organization, artwork, editing, and launcher integrations. Downloads and Activity are currently placeholders.

## Features

- Automatic game discovery across supported platforms
- Unified library with collapsible platform and installation-location groups
- Search, sorting, and category filtering
- Custom categories with persistent assignments
- Game details and editing
- Custom game names, installation locations, and launch arguments
- Manual cover artwork selection and persistent artwork caching
- Automatic artwork retrieval where supported
- Custom executable game support
- Persistent library records, settings, and group state
- Native desktop interface built with Rust and egui

## Build and run

Install stable Rust using [rustup](https://rustup.rs/).

Windows builds require the Visual Studio C++ Build Tools and Windows SDK. Linux builds require a C toolchain and the native windowing/OpenGL development libraries needed by eframe. Bundled SQLite is used for Lutris metadata.

```bash
cargo run --locked
cargo check --locked
cargo test --locked
cargo build --release --locked
```

The executable is generated under `target/debug` or `target/release`.

Open the Library to browse discovered games. Use search, sorting, and categories to organize the collection. Select a game to open its details and editing interface.

Use **Add game** to register a custom executable and **Rescan** to refresh platform discovery.

## Platform support

AIO GL currently includes adapters for:

- **Steam** — Reads local library manifests on Windows and Linux. Launching and supported installation requests use Steam URI handlers.
- **Epic Games Store** — Reads launcher indexes and local `.egstore` manifests in standard Windows game locations. Uses Epic's game-specific launch handoff.
- **GOG** — Reads Windows registry installation records and delegates launching to GOG Galaxy.
- **Heroic Games Launcher** — Reads local installed-game records in conventional Windows and Linux locations and uses the Heroic URI handler.
- **Lutris** — Reads native or Flatpak Linux database metadata and delegates launching to Lutris.
- **Custom games** — Supports manually selected executables and optional launch arguments.

Platform adapters are designed to work independently. A platform does not need to be installed for its adapter to exist.

Launchers must be installed and configured separately. An accepted launch handoff does not guarantee that a game successfully started.

Epic installation, account synchronization, and game downloads are not implemented. Nonstandard installation paths, missing metadata, and inaccessible drives can limit discovery. Cross-source matching is conservative, so duplicate entries may occur.

## Local data

AIO GL stores its data locally.

- **Windows library data:** Local AppData under `AioGl`
- **Linux library data:** `XDG_DATA_HOME` (default `~/.local/share`)
- **Windows settings:** Local AppData
- **Linux settings:** `XDG_CONFIG_HOME` (default `~/.config`)

Library records and categories persist between sessions. Group state is stored alongside category data. Existing records are retained when a source disappears, and unsupported library cache versions are protected from replacement.

## Project structure

- `src/app.rs` and `src/main.rs` manage the native window and application state.
- `src/pages/` and `src/navigation.rs` implement the interface.
- `src/discovery/` contains the shared game model, reconciliation, cache, and scan controller.
- `src/platforms/` contains independent platform adapters and launcher handoffs.
- `src/categories.rs`, `src/settings.rs`, and `src/theme.rs` manage categories, preferences, and appearance.

## Performance

AIO GL is designed to remain lightweight.

During initial testing, the optimized Windows release build used approximately **50 MB of RAM** on the developer's system. Actual resource usage and performance will vary depending on hardware, operating system, library size, and system configuration.

## Verification status

**Windows**
- Release compilation successful.
- Automated tests passed during development.
- Core Library functionality tested.
- Steam, Epic, and custom game workflows tested on the developer's system.

**Linux**
- Linux support is implemented in the platform adapters.
- Compilation and runtime validation are still pending.
- Real launcher handoffs require testing on Linux, including Nobara.

Automated tests use synthetic metadata and do not establish that every external launcher successfully discovers or starts games.

AIO GL v0.4.0 is a pre-release. Expect incomplete features and potential bugs as development continues.
