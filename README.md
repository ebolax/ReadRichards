# ReadRichards

<img src="assets/ReadRichards.png" width="128" alt="ReadRichards app icon">

ReadRichards is a native PDF reader for Apple Silicon Macs running macOS 14 Sonoma or later. It uses Rust, AppKit and PDFKit. Browse a local collection, resume a book or open a PDF for a single reading session. Files stay in their original locations. The interface is available in **English** and **Türkçe**.

[![ReadRichards screenshot](screenshot3.png)](screenshot3.png)

[![ReadRichards screenshot](screenshot1.png)](screenshot1.png)

[Getting started](#getting-started) · [Appearance and language](#appearance-and-language) · [Library](#library) · [Reader](#reader) · [Keyboard and mouse](#keyboard-and-mouse) · [Build and run](#build-and-run) · [Diagnostics](#diagnostics) · [Local packaging](#local-packaging)

For release notes, see [CHANGELOG.md](CHANGELOG.md).

## Getting started

ReadRichards opens to **Home** in the Library. Library and Reader share one window. You can read one local, unlocked PDF at a time. The app currently supports PDF only and has no link import.

At the top right, choose **Open Document** on the left for a single reading session or **Add to Library** on the right to import one or more PDFs.

| Action | What opens | What ReadRichards remembers |
| --- | --- | --- |
| **Open Document** or **File → Open Document…** (⌘O) | One PDF opens immediately in Reader. | An unlisted PDF stays outside the Library and has no saved page. A listed PDF resumes and saves progress as usual. |
| **Add to Library** or **File → Add to Library…** (⇧⌘O) | Choose one or more PDFs and stay in Library. | New paths appear as **Unread**. Existing paths keep their progress, favorites and hidden status. |
| **Open in Reader** or double-click a cover | The selected Library document. | Starts on page 1 or resumes the saved page. |
| **Continue Reading** | The document shown on the featured card. | Resumes its saved page. |
| Open a PDF from Finder | Reader opens directly, including when the app starts. | As with ⌘O, only existing Library entries resume and save progress automatically. |
| **Add to Library** in Reader | The current PDF stays open on the same page. | Saves the current page and tracks subsequent reading progress. |
| Pass a PDF path on the command line | The supplied PDF opens in Reader. | A successful open registers a new path or resumes an existing entry. |

For an unlisted PDF, the Reader toolbar shows **＋ Add to Library** beside the back button. In a narrow window, look for **＋**. Click once to add the open PDF without a file picker. The button disappears when the entry is saved. If you leave Reader without adding the PDF, it stays outside Library.

Both file pickers start in the folder of the last successfully opened document when that folder still exists. This works across restarts, including after opening an unlisted PDF. Adding files alone leaves the remembered folder unchanged. Cancelling the picker or failing to open a replacement keeps the current document and the last successful path.

[![ReadRichards screenshot](screenshot2.png)](screenshot2.png)

## Appearance and language

Open **ReadRichards → Settings…** or press **⌘,** in Library or Reader. This separate window controls the app’s appearance and language. Use the [Reader Settings sidebar](#reader-settings) for page layout, zoom and reading direction.

| Setting | Default | Choices |
| --- | --- | --- |
| **Appearance** | System | **System** follows your Mac as it switches between light and dark. **Light** and **Dark** keep the app in the selected mode. |
| **Interface Font** | System | **System**, **SF Pro Rounded**, **Manrope**, **Inter**, **Plus Jakarta Sans**, **DM Sans** and **Outfit**. |
| **Language** | English | Choose **English**, **Türkçe** or **System**. System uses Turkish when it is your Mac’s primary language and English otherwise. |

Settings apply immediately and persist across launches. The [bundled fonts](#interface-font-licenses) need no installation. Appearance and font choices affect the interface only. PDF pages retain their original colors and fonts.

To switch to Turkish, press **⌘,** and choose **Language → Türkçe**. To switch back, choose **Dil → English**. You can change languages without losing your place or your search. Standard macOS dialogs may use your Mac’s language.

## Library

### Browse and search

| Collection | Contents |
| --- | --- |
| **Home** | Highlights the most recently opened book in progress, falling back to the first visible entry. **Recently added** shows the latest additions. |
| **Library** | All non-hidden entries, newest additions first. |
| **Continue** | Documents whose saved page is past the first page and before the last. |
| **Favorites** | Visible documents marked as favorites. |
| **Hidden** | Documents excluded from every other collection. |

**Search your library** filters the current collection by filename or path as you type. Matching ignores case. Switching collections clears the query. To search the text inside a PDF, open it and press ⌘F.

The grid shows up to 12 documents at a time. Use **Previous** and **Next** for larger collections. Cards show page counts, unread or favorite indicators and progress.

Select a cover to inspect the document. A wide window shows the details panel on the right with the last opening time and file location. Smaller windows put the selected document and its actions above the grid. At narrow widths, the collection buttons move into a row.

Library uses the first page of each PDF as its cover. It [caches covers locally](#settings-and-library-data) for faster browsing and refreshes them when the original files change.

### Manage documents

Use the details panel or right-click a cover, title or page-count label. **The context menu acts on the document you clicked**, even if another document is selected in the panel.

| Action | Result |
| --- | --- |
| **Open in Reader** | Opens the document at its saved page. |
| **Add to Favorites** / **Remove from Favorites** | Toggles the favorite mark. The panel shows an outline heart for **Favorite** and a filled heart for **Favorited**. |
| **Hide** / **Unhide** | Moves the entry into or out of Hidden. Progress and favorite status survive. |
| **Reveal in Finder** | Shows the original PDF in Finder. The compact layout shortens the label to **Reveal**. |
| **Remove from Library…** | Asks for confirmation and shows the full path. Confirming clears the entry, progress, flags and cached cover. **The PDF stays on disk.** |

Choose **Hide** to keep a book and its reading position out of the other collections. Choose **Remove from Library…** to forget the entry. Cancelling removal leaves everything intact. Adding a removed PDF again creates an unread entry.

### Duplicate, unavailable and invalid files

- ReadRichards identifies documents by path. Two files named `Issue 1.pdf` in different folders have independent progress. Adding a moved file at its new path creates a separate entry.
- Adding a batch skips duplicates, including hidden entries. If some PDFs are locked, unreadable or empty, valid files are still added. The alert reports failures and lists up to five examples.
- A missing PDF remains listed as **File unavailable**. You can still change its flags or remove the entry. Restore the file at its original path to use that entry again. If the replacement has fewer pages, Reader resumes at the last available page.

## Reader

Press **Esc**, use **Back to Library (Esc)** at the top left or choose **File → Back to Library** (⎋). Narrow windows show a back arrow and **Esc**. Closing the main window with ⌘W quits the app. Use Esc to keep the Library open.

Use the bottom slider or enter a page number to jump directly to a page. The toolbar buttons and navigation keys move one step in the current layout. Choose a mode in the toolbar or open **Reader Settings** on the right.

| Mode | One navigation step |
| --- | --- |
| **Single page** | Move one page, or one half of a wide page when Split is active. |
| **Spreads** | Read the cover alone, then pages 2–3, 4–5 and so on. A sheet wider than 1.15 times its height stands alone and restarts pairing. |
| **Panel focus** | Visit four fixed regions of each page, starting at the top in reading order. |
| **Continuous** | Scroll vertically or use the navigation keys to turn pages. This is the default mode. Turn off Page gap for uninterrupted scrolling. |

### Keyboard and mouse

| Action | Shortcut or control |
| --- | --- |
| Open app Settings | ⌘, |
| Return to Library | Esc |
| Next page or layout step | →, ↓, Page Down or ⌘] |
| Previous page or layout step | ←, ↑, Page Up or ⌘[ |
| Jump to a page | ⌘L, enter a number from 1 through the page count and press Return |
| First or last page | **Go → First Page** or **Go → Last Page** |
| Pan | Hold ⌘ and drag with the left mouse button |
| Zoom around the pointer | Hold ⌘ and scroll over the document |
| Fit the current page or spread | Hold ⌘ and press the middle mouse button or scroll wheel |
| Select text | Drag across text or use ⇧⌘A to select the current page’s text |
| Copy selected text | ⌘C when the PDF permits copying |
| Search the document | ⌘F, type a query and press Return |
| Search for selected text | ⌘E |
| Next or previous match | ⌘G or ⇧⌘G, or the down and up buttons |
| Clear results | **Edit → Clear Search** or the search field’s clear button |

With the document focused, pressing → on the cover in Spreads moves to pages 2–3. In Panel focus the same key advances to the next region. The six navigation keys keep their directions in right-to-left mode. They stop at the ends of the document. Text fields retain their editing keys.

**Inspect a detail.** Point at it and hold ⌘ while scrolling to zoom in. Hold ⌘ and drag to reposition the enlarged page. The page follows the pointer until it reaches a scroll boundary. Release the mouse button to finish. Command-middle-click fits the page or spread into the reading area while keeping the current layout. Ordinary scrolling and text selection remain available without ⌘.

### Reader Settings

Reader Settings is a sidebar in the document window. Its preferences apply across documents and launches. Reading progress is saved separately for each Library path.

| Setting | Behavior |
| --- | --- |
| **Page gap** | Show or hide spacing and set the gap from 0 to 64 points. |
| **Direction** | Auto reads the PDF viewer preference and defaults to left to right. Right to left reverses the slider, toolbar arrow positions, spread order and focus order. |
| **Fit** | Smart uses page width for Continuous, the full page for ordinary paginated views and a closer view for focus regions. Choose Page, Width or Height to override the base fit. |
| **Zoom** | Adjust from 25% to 500% with the slider, −/+, reset or the 100%, 150%, 200% and 300% presets. Command-scroll updates the same value. |
| **Trim margins** | Adds 3.5% magnification without cropping the PDF. |
| **Wide pages** | Keep the full page, Split it into two steps or Rotate it clockwise. Panel focus retains four steps. |
| **Page number** | Toggle the overlay showing the page, spread or current region. |
| **Keep screen awake** | Prevent display sleep while reading. Returning to Library releases the request. |

In **Single page** and **Spreads**, **Page** and **Smart** adjust to each page or spread as you turn. Zoom is relative to the selected fit. To see the whole page even with margin trimming or panel focus enabled, hold **⌘** and click the middle mouse button.

### Text search and Live Text

Search ignores case, highlights matches temporarily and wraps at both ends. A plus sign after the result count means the scan is still running. Submitting a new query cancels the previous scan. The page indicator follows scrolling and navigation between matches.

PDFKit can use Apple’s built-in Live Text on demand for text in PDF images. For example, you may be able to find a printed word on a scanned page with ⌘F even when the PDF has no embedded text. Recognition varies by page. ReadRichards relies on PDFKit for this feature and includes no separate OCR engine.

## Settings and library data

Cargo launches, direct executable launches and the packaged app share `~/Library/Application Support/org.ebolax.readrichards/` for the current macOS account.

- **`settings.json`** stores window size and position, appearance, font, language, Reader preferences and the last opened file path.
- **`Covers/`** stores cover thumbnails. To clear the cache, quit ReadRichards and delete only this folder. Library recreates covers as needed.
- **`library.sqlite3`** stores file paths, reading progress, favorites and hidden status. Your PDFs stay in their original locations.

## Build and run

Install Xcode developer tools and native ARM64 Rust 1.101 or later. Both the Cargo package and executable are named `readrichards`. The [Cargo configuration](.cargo/config.toml) targets `aarch64-apple-darwin` and sets the minimum macOS version to 14.0. Run these commands from the repository root.

```sh
cargo run --locked --bin readrichards
cargo run --locked --bin readrichards -- "/path/to/document.pdf"
```

The first command opens Library Home. The second registers the supplied PDF and opens Reader. To read an unlisted PDF without registering it, open it from Finder or use ⌘O.

### Diagnostics

Cargo launches are quiet by default. The [runner](scripts/run-reader.sh) suppresses both application output streams, including runtime errors and messages from PDFKit, Vision and Core Graphics. Build errors remain visible. Pass `--logs` after Cargo’s `--` separator when investigating a problem.

```sh
cargo run --bin readrichards -- --logs
cargo run --bin readrichards -- --logs "/path/to/document.pdf"
cargo run -v --bin readrichards -- --logs
```

The last command also enables verbose Cargo output. You can also set `READRICHARDS_RAW_LOGS=1` to show application logs.

### Development checks

```sh
./scripts/set-version.sh --check
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --bin readrichards
cargo test --locked
```

The [AppKit smoke test](src/smoke.rs) requires a graphical macOS session and uses temporary PDFs, settings and a database. The invalid-file test can produce a Core Graphics warning even when the test passes.

### Sample documents

The [samples/](samples/) folder contains documents for manual testing. Press **⌘O** and choose [sample.pdf](samples/sample.pdf) to try the Reader without adding the file to your Library. Only PDFs are currently supported.

### Interface translations

The [English](locales/en.json) and [Turkish](locales/tr.json) translations are bundled with the app. When editing them, keep the same keys and named placeholders such as `{page}` and `{total}`. Run `cargo test --locked` to check both files, then rebuild the app.

To add a language, translate a copy of the English catalog in `locales/`, add its display name to each catalog and register it in [src/i18n.rs](src/i18n.rs).

## Local packaging

Run the [packaging script](scripts/build.sh) from the repository root. Rebuilding replaces the current version’s outputs and preserves other versions.

```sh
./scripts/build.sh
```

The script checks that the package versions in `Cargo.toml` and `Cargo.lock` agree, then runs a locked release build for `aarch64-apple-darwin`. It writes the following files to `artifacts/readrichards-<version>-macos-aarch64/`.

- `ReadRichards.app`
- `readrichards-<version>-macos-aarch64.dmg` with an Applications shortcut
- `readrichards-<version>-macos-aarch64.zip` containing the app bundle

The script includes the app and font licenses and verifies the ad hoc signature, ARM64 architecture and archives. Notarization and publication are separate steps.

## Version and cache maintenance

Run these commands from the repository root on macOS.

```sh
./scripts/set-version.sh                 # Print the current package version
./scripts/set-version.sh --check         # Check Cargo.toml and Cargo.lock
./scripts/target-diet.sh --report        # Estimate eligible cache size
./scripts/target-diet.sh --dry-run       # List candidates without deleting files
./scripts/target-diet.sh --keep 2        # Prune older copies, retaining two per group
```

To update `Cargo.toml` and `Cargo.lock` together, pass a version or prerelease identifier to `./scripts/set-version.sh`. The script uses the local Cargo cache. Run `cargo fetch --locked` first if that cache is empty. Run `./scripts/build.sh` separately to build the app and archives.

Stop builds before pruning. Without arguments, the cache script deletes older copies and keeps the newest hash per group plus entries written within two minutes. Use `--all` to delete the entire debug and release profiles, including the Apple Silicon target profiles. Both preview flags work with `--all`. Packages in `artifacts/` are preserved.

## License

ReadRichards is maintained by ebolax and distributed under the [MIT License](LICENSE). The app includes a copy at `ReadRichards.app/Contents/Resources/LICENSE`.

### Interface font licenses

ReadRichards embeds five unmodified variable fonts from Google Fonts under the SIL Open Font License 1.1. The fonts retain their own licenses. macOS supplies System and SF Pro Rounded through AppKit. The app redistributes no Apple font files.

| Family | Source | License included in Resources |
| --- | --- | --- |
| Manrope | [Google Fonts](https://github.com/google/fonts/tree/main/ofl/manrope) | [Manrope-OFL.txt](assets/Manrope/OFL.txt) |
| Inter | [Google Fonts](https://github.com/google/fonts/tree/d50d12f162efc7bde4ce60f64b03949c56c9f317/ofl/inter) | [Inter-OFL.txt](assets/Inter/OFL.txt) |
| Plus Jakarta Sans | [Google Fonts](https://github.com/google/fonts/tree/d50d12f162efc7bde4ce60f64b03949c56c9f317/ofl/plusjakartasans) | [PlusJakartaSans-OFL.txt](assets/PlusJakartaSans/OFL.txt) |
| DM Sans | [Google Fonts](https://github.com/google/fonts/tree/d50d12f162efc7bde4ce60f64b03949c56c9f317/ofl/dmsans) | [DMSans-OFL.txt](assets/DMSans/OFL.txt) |
| Outfit | [Google Fonts](https://github.com/google/fonts/tree/d50d12f162efc7bde4ce60f64b03949c56c9f317/ofl/outfit) | [Outfit-OFL.txt](assets/Outfit/OFL.txt) |

The packaging script copies [Font-Notices.txt](assets/Font-Notices.txt) and all five original license texts into `ReadRichards.app/Contents/Resources/`. When distributing a standalone executable, include these six files alongside the MIT license.
