<img src="assets/ReadRichards.png" width="112" alt="ReadRichards app icon">

# ReadRichards

ReadRichards is a native PDF reader for Apple Silicon Macs running macOS 14 Sonoma or later. It opens local documents in place, remembers reading progress and uses PDFKit for text selection and search.

## Build and run

Install Xcode developer tools and a native ARM64 Rust toolchain (1.101 or later). The Cargo package and executable are both named `readrichards`. The project targets `aarch64-apple-darwin` through [Cargo configuration](.cargo/config.toml). Run these commands from the repository root.

```sh
cargo run --locked
cargo run --locked --bin readrichards -- "/path/to/document.pdf"
```

Choose **File → Open PDF…** (Command-O) to view a local, unlocked PDF. The app displays one document at a time. A successful open replaces the current document. Cancelling the dialog or choosing an unreadable file keeps the current document and the last successful path. The next Open PDF dialog starts in that document’s folder, even after restarting the app. If the folder is missing, macOS chooses the starting location. Closing the window quits the app.

PDF is the only supported format. [The shared reader](src/reader.rs) handles navigation and search controls. [The PDFKit backend](src/reader/pdf.rs) implements the [document interface](src/reader/document.rs).

## Reading a PDF

Use the top-left arrow to return to the welcome screen. The bottom bar lets you drag to a page, enter its number or step through the current layout. Choose a mode from the top menu or open **Reader Settings** on the right.

| Mode | Navigation |
| --- | --- |
| Single page | Move one sheet at a time. |
| Spreads | Read the cover alone, then pages 2–3, 4–5 and so on. A sheet wider than 1.15 times its height stands alone and restarts pairing. |
| Panel focus | Step through four fixed regions per page, starting at the top in reading order. |
| Continuous | Scroll vertically. Turn off **Page gap** for uninterrupted reading. This is the default mode. |

**Reader Settings** controls page spacing, direction, fit, zoom (25–500%), the page number overlay and display sleep while reading. Automatic direction uses the PDF viewer preference and falls back to left to right. Right-to-left mode reverses the slider, arrow positions, spread order and focus order.

Smart fit uses page width for scrolling, the full sheet for paginated reading and a closer view for focus regions. Choose Page, Width or Height to override it. Trim margins adds 3.5% magnification. Wide pages can stay intact, advance in two halves or turn clockwise. Panel focus keeps its four steps. These display changes never write to the PDF.

| Action | Shortcut or control |
| --- | --- |
| Previous or next page | ⌘[ or ⌘] and the left and right toolbar buttons |
| Jump to a page | ⌘L, enter a number from 1 through the page count, then press Return |
| First or last page | Go → First Page or Last Page |
| Select text | Drag across text, or use ⇧⌘A to select the current page's text |
| Copy the selection | ⌘C when permitted by the document |
| Find in the document | ⌘F, type a query, then press Return |
| Search for selected text | ⌘E |
| Next or previous match | ⌘G or ⇧⌘G, or the down and up buttons |
| Clear results | Edit → Clear Search or the search field's clear button |

ReadRichards never performs OCR. Search and selection use only text already present in the PDF. Image-only pages remain viewable.

The page number follows scrolling. Search ignores case, highlights matches, and wraps at both ends. A plus sign after the result count means the scan is still running. Submitting a new query cancels the previous scan. Search highlights are temporary and never modify the PDF.

## Development checks

```sh
./scripts/set-version.sh --check
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The [smoke test](src/smoke.rs) requires a graphical macOS session. It opens a temporary PDF and checks the file picker, reading modes, search, selection, document replacement, JSON settings and SQLite page restoration. Ordinary launches use your real settings and library.

## Local packaging

Run `./scripts/build-appkit.sh` from the repository root to build a local release. The script reads the Cargo version and writes three files to `artifacts/readrichards-<version>-macos-aarch64/`. The 0.2.2 build creates the following files.

- `ReadRichards.app`
- `readrichards-0.2.2-macos-aarch64.dmg` with an Applications shortcut
- `readrichards-0.2.2-macos-aarch64.zip` containing the app bundle

Rebuilding replaces the same version's outputs and preserves other versions. The script uses ad hoc signing and skips notarization and publishing.

The packaging script installs `target/aarch64-apple-darwin/release/readrichards` as `ReadRichards.app/Contents/MacOS/ReadRichards`. The bundle identifier is `app.readrichards.reader.appkit`. The packaging script converts [the app icon](assets/ReadRichards.png) to ICNS using macOS tools.

The [GitHub workflow](.github/workflows/ci.yml) runs checks on pushes and pull requests. Manual runs and matching version tags such as `v0.2.2` also upload the ZIP and DMG as workflow artifacts. The workflow does not publish releases.

## Settings and library

Cargo runs, direct executable launches and the packaged app share `~/Library/Application Support/org.ebolax.readrichards/` for the current macOS account.

- `settings.json` stores the normal window frame, shared reader preferences under `reader` and the last successfully opened file path under `last_document`. Updates preserve unknown keys and replace the file atomically. Invalid JSON is left untouched.
- `library.sqlite3` stores document paths, page counts and last-opened times in `documents`. The `reading_progress` table stores the last page (starting at 1) and update time per document.

Opening a document successfully registers it automatically. Reopening the same path resumes the saved page. If the document has fewer pages, the reader uses the last available page. Moving a file creates a separate entry when opened at its new path. The library does not copy document contents. The app has no library browser or separate application preferences window yet.

## Version and cache maintenance

Run these commands from the repository root on macOS.

```sh
./scripts/set-version.sh                 # Print the current package version
./scripts/set-version.sh --check         # Check Cargo.toml and Cargo.lock
# ./scripts/set-version.sh 0.2.3         # Example version change
./scripts/target-diet.sh --report        # Estimate eligible cache size
./scripts/target-diet.sh --dry-run       # List candidates without deleting files
./scripts/target-diet.sh --keep 2        # Prune older copies, retaining two per group
```

The version script accepts prereleases such as `0.2.3-beta.1`. It updates Cargo.toml and Cargo.lock using the local Cargo cache. Run `cargo fetch --locked` first if that cache is empty. Run `./scripts/build-appkit.sh` separately to package the new version.

Stop builds before pruning. Without arguments, the cache script deletes older copies and keeps the newest hash per group plus entries written within two minutes. Use `--all` to delete the entire debug and release profiles, including the Apple Silicon target profiles. Both preview flags work with `--all`. Packages in `artifacts/` are preserved.

## License and attribution

ReadRichards is maintained independently under the [MIT License](LICENSE). The project originated from [Koma by Pixlox](https://github.com/Pixlox/Koma). The original copyright and permission notice remains in the repository and at `ReadRichards.app/Contents/Resources/LICENSE`.
