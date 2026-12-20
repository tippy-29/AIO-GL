# AIO GL

AIO GL is a lightweight native desktop game library built with Rust, egui and eframe. Library discovery and launcher handoffs are implemented. Downloads and Activity remain placeholders. Development is in the final polish stage.

## Build and run

Install stable Rust with [rustup](https://rustup.rs/). Windows builds require the Visual Studio C++ Build Tools and Windows SDK. Linux builds require a C toolchain and the native windowing/OpenGL development libraries needed by eframe. Bundled SQLite is used for Lutris metadata.

~~~text
cargo run --locked
cargo check --locked
cargo test --locked
cargo build --release --locked
~~~

The executable is under target/debug or target/release. Open the Library to search, sort, group and categorize games. Use Add game for a custom executable and Rescan to refresh discovery. The card menu provides details and category management.

## Platform support

- Steam reads local library manifests on Windows and Linux. Play and supported Install requests use Steam URI handlers.
- Epic on Windows reads launcher indexes and local .egstore manifests in standard game folders. It uses Epic's documented installation-path URI. Custom folders without launcher indexes may be missed.
- GOG reads Windows registry records and hands off to Galaxy in its standard location.
- Heroic reads local installed-game records in conventional Windows and Linux locations and uses the heroic URI handler.
- Lutris reads native or Flatpak Linux database metadata and delegates launches to the corresponding client.
- Custom games use a selected executable and optional arguments, one per line.

Launchers must be installed and configured separately. An accepted handoff does not confirm that a game started. Epic installation, account synchronization and downloads are not implemented. Missing metadata, nonstandard paths and inaccessible drives can limit discovery. Cross-source matching is conservative and duplicates can remain.

## Local data

Library records and categories are stored under AioGl in Local AppData on Windows or XDG_DATA_HOME (default ~/.local/share) on Linux. Settings use Local AppData on Windows or XDG_CONFIG_HOME (default ~/.config) on Linux. Group state is stored with categories. Existing records are retained when sources disappear. Unsupported library cache versions are protected from replacement.

## Structure

- src/app.rs and src/main.rs manage the native window and application state.
- src/pages/ and src/navigation.rs implement the interface.
- src/discovery/ contains the shared model, reconciliation, cache and scan controller.
- src/platforms/ contains independent adapters and launcher handoffs.
- src/categories.rs, src/settings.rs and src/theme.rs manage preferences and appearance.

## Verification status

Windows compilation and automated tests have been run during development. Linux compilation, runtime behavior and real launcher handoffs require validation on Linux, including Nobara. Automated tests use synthetic metadata and do not establish that external launchers successfully start games.
