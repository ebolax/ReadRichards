# ReadRichards changelog

## Unreleased

The working tree targets version 0.2.2.

### Added

- Added a native Rust reader for local PDFs on Apple Silicon Macs running macOS 14 or later. AppKit handles the window, menus and file picker. PDFKit handles viewing, selection and asynchronous search.
- Added page navigation, a slider, a page number overlay, keyboard shortcuts and a return button. Reader Settings offers single pages, spreads, four-region panel focus and continuous scrolling with optional gaps.
- Added persistent preferences for reading direction, fit, zoom, margin trimming, wide pages and display sleep.
- Added a SQLite library that resumes each document by path. The Open PDF dialog starts in the last successfully opened document’s folder.
- Added an original ReadRichards icon and local packaging for the app, DMG and ZIP.
- Added graphical smoke tests with temporary documents and storage, Cargo version checks and build cache maintenance tools.

### Changed

- Renamed the Cargo package and executable to `readrichards`. Updated version validation and packaging to use the new name.
- Raised the minimum Rust version to 1.101 and aligned macOS CI with Rust and Cargo 1.101.0.
- Consolidated native development into one root Cargo package with sources in `src/`. The build targets `aarch64-apple-darwin`.
- Replaced the legacy release workflow with native macOS checks and artifact builds. Manual runs and version tags produce downloadable archives without publishing a release.
- Kept the existing bundle identifier and application data directory. Window geometry and reader settings share `settings.json`. Existing Webtoon preferences open in Continuous mode with Page gap off.
- Updated the MIT copyright notice for ReadRichards in the repository and app bundle.

### Removed

- Retired the Tauri reader, legacy core, browser demo, JavaScript dependencies, connectors, legacy fixtures and release tooling from the active project. The native reader currently supports PDF only.
