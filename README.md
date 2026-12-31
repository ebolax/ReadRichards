# ReadRichards

<img src="assets/ReadRichards.png" width="128" alt="ReadRichards app icon">

ReadRichards is a native document, ebook and comic reader for **Apple Silicon Macs running macOS 14 Sonoma or later**. Open a file for a single session or add it to your Library to save your progress. Your files stay in their original locations.

<a href="https://buymeacoffee.com/ebolax" target="_blank">
  <img src="https://cdn.buymeacoffee.com/buttons/v2/default-yellow.png" alt="Buy Me A Coffee" height="45">
</a>

#

## Features

See the [1.0.0 release notes](CHANGELOG.md#100) for an overview of the first stable release.

- **14 formats** — Read PDF, DjVu, DOC, DOCX, ODT, RTF and TXT documents, EPUB, MOBI, AZW3 and FB2 ebooks, and CBZ, CBR and CB7 comics.
- **Personal library** — Browse covers, filter by filename or path, mark favorites, hide books and resume at your saved page.
- **Drag and drop** — Drop files onto Library to add them or a single file onto Reader to open it.
- **Four reading modes** — Read single pages or spreads, or scroll vertically or horizontally. For manga, choose right-to-left reading and split wide pages.
- **Search and selection** — Find and copy text in documents and ebooks. Apple’s Live Text can also recognize text in some scanned PDFs.
- **Reading controls** — Turn pages with the keyboard, pan and zoom with the mouse, or fit pages to the window.
- **Appearance and language** — Choose a theme and interface font. Switch between English, Turkish, German, Spanish and French.

[Install](#install-with-homebrew) · [Getting started](#getting-started) · [Formats](#supported-formats) · [Library](#library) · [Reader](#reader) · [Shortcuts](#keyboard-and-mouse) · [Settings](#appearance-and-language) · [Build](#build-and-run) · [Changelog](CHANGELOG.md)

[![ReadRichards Library](screenshot3.png)](screenshot3.png)

## Install with Homebrew

Install the [ReadRichards cask](https://github.com/ebolax/homebrew-tap/blob/main/Casks/readrichards.rb) with [Homebrew](https://brew.sh/).

```sh
brew install --cask ebolax/tap/readrichards
```

The fully qualified name [grants trust to this cask](https://docs.brew.sh/Tap-Trust). You can install it without granting trust to the entire tap.

| Task | Command |
| --- | --- |
| Upgrade | `brew upgrade --cask ebolax/tap/readrichards` |
| Uninstall | `brew uninstall --cask ebolax/tap/readrichards` |

### Install from a DMG or ZIP

Download the Apple Silicon DMG or ZIP from [GitHub Releases](https://github.com/ebolax/ReadRichards/releases/latest). Open the DMG and drag **ReadRichards** onto the **Applications** shortcut, or extract the ZIP and move `ReadRichards.app` to **Applications**.

This README describes the current source tree. The Homebrew cask and published releases may have fewer features. To try the current source, see [Build and run](#build-and-run).

## First launch and Gatekeeper

The [packaging script](scripts/release.sh) signs `ReadRichards.app` with an ad hoc signature and skips Apple notarization. Gatekeeper may block a downloaded copy on first launch.

1. Open **ReadRichards** from **Applications** in Finder. If it opens, you’re done.
2. If macOS cannot verify the developer or check the app for malicious software, dismiss the alert. Continue only if you trust the source and are confident the app is intact.
3. Open **System Settings → Privacy & Security**. Under **Security**, find the notice for ReadRichards and click **Open Anyway**.
4. Authenticate if prompted and confirm **Open**.

**If macOS says the app is damaged or will harm your Mac, stop.** Do not override that warning. See Apple’s [Safely open apps on your Mac](https://support.apple.com/en-us/102445) for guidance.

## Getting started

ReadRichards starts on **Home**. Choose where to open or add a file based on whether you want to keep your place.

| Action | What happens |
| --- | --- |
| **Open Document** (⌘O) or open from Finder | Open one file. A Library book resumes at its saved page. An unlisted file stays out of the Library. |
| **Add to Library** (⇧⌘O) or drop files onto Library | Add one or more files without opening them. Double-click a cover to start reading. |
| Drop a file onto Reader | Replace the current document using the same rules as ⌘O. Dropping multiple files leaves the current document open. |
| Click **Add to Library** in Reader | Save the open file’s path and current page. This button appears only for unlisted files. |

When you add multiple files, **Adding to Library…** shows the current filename and its position in the batch. For example, `3 / 20` means ReadRichards is checking the third file. The bar advances after each file, including duplicates and unreadable files. The panel closes automatically before any import report appears.

For example, open a new comic with **⌘O**, turn to page 3 and click **Add to Library**. Press **Esc**, then double-click its cover. Reader resumes on page 3.

Press **Esc** to return to Library. If the search field has focus, press **Esc** once to leave the field and again to return to Library. Closing the main window quits the app.

[![ReadRichards Reader](screenshot1.png)](screenshot1.png)

## Supported formats

You can read one local, unencrypted document at a time. All fourteen formats support the four [reading modes](#reading-modes), cover thumbnails and saved progress in the Library.

| Format | What to expect |
| --- | --- |
| **PDF** | Search and select text. Copying depends on the document’s permissions. Apple’s Live Text may also recognize text in scanned pages. |
| **DjVu** | Open a single page or a bundled multi-page `.djvu` file. Search and copy existing text when available. See [DjVu documents](#djvu-documents). |
| **DOC, DOCX** | Read Word documents without installing Microsoft Word. Older RTF documents saved with a `.doc` extension also open directly. |
| **ODT** | Read OpenDocument Text (`.odt`) files without installing LibreOffice. Search, select and copy text while keeping the original file unchanged. |
| **EPUB** | Read DRM-free ebooks in chapter order, search across chapters and select text. See [EPUB books](#epub-books) for layout details. |
| **MOBI** | Read classic DRM-free Mobipocket books with text and embedded images. See [MOBI books](#mobi-books) for compatibility. |
| **AZW3** | Read DRM-free Kindle Format 8 books with embedded raster images. See [AZW3 books](#azw3-books) for compatibility. |
| **FB2** | Read uncompressed FictionBook 2 books with nested sections, notes and embedded images. See [FB2 books](#fb2-books). |
| **RTF** | Read formatted text, including older RTF files with Turkish characters. |
| **TXT** | A fixed-width font preserves indentation and displays markup literally. Use UTF-8 (with or without a byte order mark) or UTF-16 with a byte order mark. |
| **CBZ, CBR, CB7** | Read comics in ZIP, RAR or 7-Zip archives without unpacking them. Pages are images, so text search, selection and copying are unavailable. |

### DjVu documents

ReadRichards renders the original page images. Each file must contain all its pages and resources. Indirect documents that reference separate files are unsupported. Limits are 512 MiB per file, 10,000 pages, 20,000 components, 32 million pixels per page and 8 million bytes of embedded text.

Try opening [sample.djvu](samples/sample.djvu) and searching for `proclamations` with **⌘F**. Drag selection and highlights follow the text regions stored in the document, often whole words. Pages without position data may still support text search and whole-page copying. Image-only files open with search and selection disabled. ReadRichards does not perform OCR on DjVu pages.

### Page layout for Word, ODT, RTF and TXT files

ReadRichards uses macOS TextKit to lay out DOC, DOCX, ODT, RTF and TXT files on A4 pages. Zooming or resizing the window keeps page numbers stable. Page breaks and fonts may differ from the original application. Complex tables, fields, charts and embedded objects may change or be omitted.

### Ebook layout

EPUB, MOBI, AZW3 and FB2 share a [Rust layout engine](src/reader/paged/ebook.rs). It uses `cosmic-text` for shaping and line breaks and Swash for drawing glyphs. Pages keep their A4 dimensions when you zoom or resize the window. The reader displays embedded raster images, simplifies publisher styling and skips scripts and remote resources.

The Library uses the first rendered page for EPUB. For MOBI, AZW3 and FB2, it uses the embedded cover when available and falls back to the first rendered page.

ReadRichards saves a page number. If an update changes the page breaks, use **⌘F** to find a phrase near your previous position.

### EPUB books

ReadRichards follows the book’s reading order, skips chapters marked as non-linear and reads UTF-8 XHTML. It handles named characters such as `&ldquo;` and `&rdquo;` in EPUB 2 books. Fixed-layout books may look different from the publisher’s design.

Try searching [sample.epub](samples/sample.epub) for `artificial intelligence` to reach the last chapter.

### MOBI books

Classic Mobipocket books can use UTF-8 or Windows-1252. For compatible hybrid books, ReadRichards reads the classic MOBI section. Standalone Kindle Format 8 files use the [AZW3 reader](#azw3-books).

Try searching [sample.mobi](samples/sample.mobi) for `declaração dos direitos humanos` to reach the Portuguese text.

### AZW3 books

ReadRichards reconstructs chapters from standalone Kindle Format 8 (KF8) books with indexed UTF-8 text. Each section starts on a new page. The reader skips embedded fonts and publisher stylesheets.

Both MOBI and AZW3 support uncompressed and PalmDOC-compressed text. HUFF/CDIC compression, DRM and fixed-layout rendering are unsupported.

Try searching [sample.azw3](samples/sample.azw3) for `Alice's Evidence` to reach Chapter XII of *Alice’s Adventures in Wonderland*.

### FB2 books

ReadRichards reads uncompressed FictionBook 2 XML in document order, including nested sections, verse and additional bodies such as notes. Each top-level section after the first starts on a new page. Supported encodings include UTF-8 and explicitly declared Windows-1251. For `.fb2.zip` archives, extract the `.fb2` file before opening it.

To try search in [sample.fb2](samples/sample.fb2), select a word that appears more than once and press **⌘E**. Use **⌘G** and **⇧⌘G** to move between matches.

### Ebook import limits

| Format | Maximum file size | Content limits |
| --- | --- | --- |
| EPUB | 512 MiB | 20,000 entries, 128 MiB of decompressed resources read, 8 MiB per chapter |
| MOBI, AZW3 | 256 MiB | 16 million bytes of decompressed markup |
| FB2 | 64 MiB | 200,000 XML nodes |

All four formats limit extracted text to 8 million bytes and individual embedded images to 32 MiB. For FB2, the image limit applies after Base64 decoding.

### Comic archives

ReadRichards displays images in natural filename order, so `2.jpg` comes before `10.jpg`. Nested folders are supported. Hidden files, macOS metadata and non-image files are skipped. The first image becomes the cover.

Use a single unencrypted archive containing JPEG, PNG, GIF, WebP, BMP or TIFF images. A damaged page or a compression method unsupported by your version of macOS can prevent opening. Large books need temporary disk space. Each book can contain up to 10,000 pages and 2 GiB of unpacked image data. Each image must fit within 64 MiB and 64 megapixels.

## Library

### Browse and search

| Collection | Contents |
| --- | --- |
| **Home** | Your most recently opened book in progress, or the first visible book, plus recent additions. |
| **Library** | All visible books, newest additions first. |
| **Continue** | Books you’ve read past the first page but haven’t finished. |
| **Favorites** | Visible books you’ve marked as favorites. |
| **Hidden** | Books excluded from the other collections. |

**Search your library** filters the current collection by filename or path as you type. Switching collections clears the search. To search inside an open document, press **⌘F**.

The grid shows **up to 24 books per page**. Scroll to see the remaining rows. When there are more than 24 results, use **Next** and **Previous** to move between pages.

Select a cover to see the full title, reading progress, last opened date and file location. Right-click a cover or title to act on that book, even when another book is selected.

[![ReadRichards Library](screenshot4.png)](screenshot4.png)

### Manage your books

- **Add to Favorites** marks a book for quick access.
- **Hide** keeps a book out of the other collections while preserving its progress and favorite status. Choose **Unhide** in Hidden to bring it back.
- **Reveal in Finder** shows the original file.
- **Remove from Library…** asks for confirmation, then clears the book’s progress, flags and cached cover. **The file stays on disk.** Adding it again starts a new reading history.
- **Clear Library…** at the bottom of the sidebar removes all books, including hidden books and those outside the current search. In a narrow window, use the trash icon at the end of the navigation row. The confirmation shows the total number of books and defaults to **Cancel**. **Remove All** permanently clears reading progress, favorites, hidden status and cached covers. Your files and app settings stay intact.

ReadRichards identifies each book by its file path. Two files with the same name in different folders have separate reading histories. Adding a file again at the same path preserves its existing progress. When you add several files, ReadRichards skips duplicates and reports any files it couldn’t open.

If a file moves, its entry shows **File unavailable**. Restore the file to its original location to keep its history. Adding it from the new location creates a separate entry.

## Reader

### Reading modes

Choose a mode in the toolbar or in **Reader Settings**. Use the page slider or press **⌘L** to jump to a specific page.

| Mode | How it works |
| --- | --- |
| **Single page** | Read one page at a time. Use the arrow keys to turn pages even when zoomed in. |
| **Spreads** | Read the cover alone, then pages 2–3, 4–5 and so on. Wide pages stand alone and pairing resumes afterward. |
| **Horizontal** | Read a continuous row of pages. Scroll down to advance, scroll up to go back or swipe horizontally on a trackpad. |
| **Continuous** | Scroll vertically through the document. This is the default mode. |

**For manga**, try **Horizontal** with **Direction** set to **← Right** and **Fit → Smart**. Page 1 starts on the right. Scroll down to bring page 2 into view from the left. Turn off **Page gap** for a seamless row.

**For enlarged documents other than PDFs**, use the wheel to read down the page in Single page or Spreads. Once you reach the bottom, scroll again to advance. Scroll up at the top to go back. PDFs use PDFKit’s native vertical scrolling. The navigation keys work across formats.

### Keyboard and mouse

| Action | Shortcut or control |
| --- | --- |
| Open a document | ⌘O |
| Add files from Library | ⇧⌘O |
| Open app Settings | ⌘, |
| Return to Library | Esc (twice when the document search field has focus) |
| Next page or layout step | →, ↓, Page Down or ⌘] |
| Previous page or layout step | ←, ↑, Page Up or ⌘[ |
| Jump to a page | ⌘L, enter the page number and press Return |
| First or last page | **Go → First Page** or **Go → Last Page** |
| Scroll or turn pages | Scroll down to advance or up to go back. |
| Pan | Hold ⌘ and drag with the left mouse button |
| Zoom around the pointer | Hold ⌘ and scroll over the document |
| Fit the current page or spread | Hold ⌘ and press the middle mouse button or scroll wheel |
| Select text | Drag across text or use ⇧⌘A to select the current page’s text |
| Copy selected text | ⌘C |
| Search the document | ⌘F, type a query and press Return |
| Search for selected text | ⌘E |
| Next or previous match while editing the search field | Return or ⇧Return (also works with keypad Enter) |
| Next or previous match | ⌘G or ⇧⌘G, or the down and up buttons |
| Leave the search field and keep the results | Esc |
| Clear results | **Edit → Clear Search** or the search field’s clear button |

The navigation keys keep their directions in right-to-left mode. For example, **→** still advances to the next page or spread. When you’re typing in a search or page field, the arrow keys move the cursor.

[![ReadRichards screenshot](screenshot2.png)](screenshot2.png)

### Reader Settings

Reader preferences apply across documents and launches. Each Library book keeps its own page number.

| Setting | Behavior |
| --- | --- |
| **Page gap** | Adjust the space between pages or turn it off for uninterrupted scrolling. |
| **Direction** | Auto follows the PDF’s reading direction when available and otherwise starts on the left. Choose **← Right** to reverse the page order in Spreads and Horizontal, the slider and the toolbar arrows. |
| **Fit** | **Smart** fits the width for split pages and Continuous mode, the height in Horizontal mode and the full page or spread otherwise. Choose **Page**, **Width** or **Height** to override it. |
| **Zoom** | Zoom from 25% to 500% relative to the selected fit. |
| **Trim margins** | Enlarge the page slightly to reduce visible margins. |
| **Wide pages** | Keep the full page, split it into two reading steps or rotate it clockwise. |
| **Page number** | Show or hide the current page, spread or half-page indicator. |
| **Keep screen awake** | Prevent display sleep while reading. Returning to Library lets the display sleep normally. |

### Text search and Live Text

In any supported document or ebook, press **⌘F**, enter a word or phrase and press **Return**. Comic archives and image-only DjVu files have no text search. Search ignores case and highlights matches. The search field keeps focus so you can edit your query, press **Return** again for the next match or **⇧Return** for the previous one. Keypad Enter works the same way.

With ten matches, the counter starts at `1 / 10`. Press **⇧Return** to wrap to `10 / 10`, then **Return** to go back to `1 / 10`. In PDFs, a plus sign after the result count means the search is still running.

Press **Esc** to return focus to the document. Your search text and highlights stay visible. **⌘G** and **⇧⌘G** still move between matches. Press **Esc** again to return to the Library.

**Live Text is available only in PDFs.** Depending on the scan, you may be able to search for a printed word even when the page has no embedded text. In other searchable formats, search covers only imported text. For example, a word in an ODT paragraph is searchable, but the same word inside an embedded image is not.

## Appearance and language

Press **⌘,** in Library or Reader to open **ReadRichards → Settings…**. Changes take effect immediately and are saved for future sessions.

- **Language** defaults to **English**. Choose **Türkçe**, **Deutsch**, **Español** or **Français**, or select **System** to follow your Mac’s primary language. Regional variants such as French (Canada) use the matching translation. Unsupported languages fall back to English.
- **Appearance** follows your Mac by default. Choose **Light** or **Dark** to keep the app in one theme.
- **Interface Font** defaults to **System**. You can also choose **SF Pro Rounded**, **Manrope**, **Inter**, **Plus Jakarta Sans**, **DM Sans** or **Outfit**. The [bundled fonts](#interface-font-licenses) need no installation.

You can change the interface language without losing your place or search. Standard macOS dialogs may still use your Mac’s language. Appearance and font settings affect only the interface.

## Settings and library data

ReadRichards stores its data in `~/Library/Application Support/org.ebolax.readrichards/` for the current macOS account.

- **`settings.json`** stores window size and position, appearance, font, language, Reader preferences and the last opened file path.
- **`Covers/`** stores cover thumbnails. To clear the cache, quit ReadRichards and delete only this folder. Library recreates covers as needed.
- **`library.sqlite3`** stores file paths, page counts, reading progress, last-opened times, favorites and hidden status. Your files stay in their original locations.

## Build and run

ReadRichards uses Rust, AppKit and PDFKit. Install Xcode developer tools and native ARM64 Rust 1.101 or later. The project selects the `stable` channel through [rust-toolchain.toml](rust-toolchain.toml). Both the Cargo package and executable are named `readrichards`. The [Cargo configuration](.cargo/config.toml) targets `aarch64-apple-darwin` and sets the minimum macOS version to 14.0. Run these commands from the repository root.

```sh
cargo run --locked --bin readrichards
cargo run --locked --bin readrichards -- "/path/to/document.pdf"
```

The first command opens Library Home. The second registers the supplied document and opens Reader. To read an unlisted document without registering it, open it from Finder or use ⌘O.

### Diagnostics

Cargo launches are quiet by default. The [runner](scripts/run-reader.sh) suppresses both application output streams, including runtime errors and messages from PDFKit, Vision and Core Graphics. Build errors remain visible. Pass `--logs` after Cargo’s `--` separator when investigating a problem.

```sh
cargo run --locked --bin readrichards -- --logs
cargo run --locked --bin readrichards -- --logs "/path/to/document.pdf"
cargo run --locked -v --bin readrichards -- --logs
```

The last command also enables verbose Cargo output. Setting `READRICHARDS_RAW_LOGS=1` has the same effect as `--logs`. The runner leaves test output visible.

### Development checks

```sh
./scripts/set-version.sh --check
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --bin readrichards
cargo test --locked
```

The [AppKit smoke test](src/smoke.rs) requires a graphical macOS session. It uses generated PDFs, temporary copies of sample files, disposable settings and a temporary database. The invalid PDF test can produce a Core Graphics warning even when it passes. If you replace a sample, check the expected text and page numbers in [Reader tests](src/reader/smoke.rs).

### Sample documents

Press **⌘O** and choose a file from [samples/](samples/) to try Reader without adding it to your Library.

| Category | Sample files |
| --- | --- |
| Documents | [PDF](samples/sample.pdf), [DjVu](samples/sample.djvu), [DOC](samples/sample.doc), [DOCX](samples/sample.docx), [ODT](samples/sample.odt), [RTF](samples/sample.rtf), [TXT](samples/sample.txt) |
| Ebooks | [EPUB](samples/sample.epub), [MOBI](samples/sample.mobi), [AZW3](samples/sample.azw3), [FB2](samples/sample.fb2) |
| Comics | [CBZ](samples/sample.cbz), [CBR](samples/sample.cbr), [CB7](samples/sample.cb7) |

### Interface translations

The [English](locales/en.json), [Turkish](locales/tr.json), [German](locales/de.json), [Spanish](locales/es.json) and [French](locales/fr.json) translations are bundled with the app. When editing them, keep the same keys and named placeholders such as `{page}` and `{total}`. Run `cargo test --locked` to check all five catalogs, then rebuild the app.

To add a language, translate a copy of the English catalog in `locales/`, add its display name to each catalog and register it in [src/i18n.rs](src/i18n.rs). Test the language switch in both Library and Reader in [src/smoke.rs](src/smoke.rs).

## Local packaging

Run the [release script](scripts/release.sh) with `--dry-run` to build the current version locally. Specify the flag exactly once, before the version.

```sh
./scripts/release.sh --dry-run "$(./scripts/set-version.sh)"
```

The script checks that the package versions in `Cargo.toml` and `Cargo.lock` agree, then runs a locked release build for `aarch64-apple-darwin`. It writes the following files to `artifacts/readrichards-<version>-macos-aarch64/`.

- `ReadRichards.app`
- `readrichards-<version>-macos-aarch64.dmg` with an Applications shortcut
- `readrichards-<version>-macos-aarch64.zip` containing the app bundle

The script includes the app, DjVu decoder and font licenses and verifies the ad hoc signature, ARM64 architecture and archives. Notarization and publication are separate steps.

### Test a specific version

For example, to build the first stable version locally, run the following command from the 1.0.0 source tree.

```sh
./scripts/release.sh --dry-run 1.0.0
```

A dry run builds the current working tree, including uncommitted changes. If the requested version differs from the package version, the script changes the version in a temporary copy. It leaves the original Cargo files unchanged and exits before any Git or GitHub operations.

**Dry runs and published builds use the same output directory.** Rebuilding replaces the app, DMG and ZIP for the requested version and preserves other versions.

A normal dry run requires one non-empty section for the requested version in [CHANGELOG.md](CHANGELOG.md). With `RC_REPACK=1`, the version must match the current package version and the script skips release notes.

## Publish a GitHub release

Use [release.sh](scripts/release.sh) from a clean `main` checkout with push access to `ebolax/ReadRichards`. Authenticate the GitHub CLI with `gh auth login` and run the [development checks](#development-checks) first. Review third-party licenses before publishing.

**Running `./scripts/release.sh X.Y.Z` publishes a release.** Replace `X.Y.Z` with the intended stable version. For a local build, use [`--dry-run`](#local-packaging).

Publication rejects prereleases and versions older than the current package version. If the version changes, it updates and commits `Cargo.toml` and `Cargo.lock`. It then builds the ARM64 packages, pushes `main` and the `vX.Y.Z` tag atomically to `origin`, and publishes the DMG and ZIP as the latest GitHub release. The release uses the same ad hoc signature as the local build.

Before publishing, add and commit exactly one non-empty `## X.Y.Z` section for the new version at the top of [CHANGELOG.md](CHANGELOG.md). The script uses the section body as the GitHub release notes. Use `###` headings within each release.

If a push or upload fails, check GitHub for an existing release before retrying. The script can reuse a tag pointing to the same commit.

### Replace packages on an existing release

Run `RC_REPACK=1 ./scripts/release.sh X.Y.Z` from a clean `main` checkout at the release commit. The package version must match `X.Y.Z`, the remote tag `vX.Y.Z` must point to HEAD and the GitHub release must already exist. The script rebuilds the packages and uploads the DMG first, then the ZIP. It leaves the version, Git history, tags and release notes unchanged.

**Back up the existing packages first.** GitHub CLI's `--clobber` deletes matching assets before uploading replacements. If the upload fails, check both assets and rerun the same command to restore missing packages. Verify any published checksums after replacement.

## Version and cache maintenance

Run these checks from the repository root. They leave build artifacts intact.

```sh
./scripts/set-version.sh                 # Print the current package version
./scripts/set-version.sh --check         # Check Cargo.toml and Cargo.lock
./scripts/target-diet.sh --report        # Estimate eligible cache size
./scripts/target-diet.sh --dry-run       # List candidates without deleting files
```

To update `Cargo.toml` and `Cargo.lock` together, pass a complete version such as `1.0.1` to `./scripts/set-version.sh`. The script uses the local Cargo cache. Run `cargo fetch --locked` first if the cache is empty. Use the [local packaging command](#local-packaging) to build the app and archives without publishing.

**Stop builds before pruning.** Running `./scripts/target-diet.sh` without arguments deletes older cache entries. It keeps the newest hash per group and entries written within the last two minutes. Use `--keep 2` to retain two hashes per group.

The `--all` option deletes the entire debug and release profiles, including the Apple Silicon target profiles. Preview it with `./scripts/target-diet.sh --all --dry-run` or `--all --report`. Packages in `artifacts/` are preserved.

## License

ReadRichards is maintained by ebolax and distributed under the [MIT License](LICENSE). The app includes a copy at `ReadRichards.app/Contents/Resources/LICENSE`.

The app includes the [MIT license](assets/DjVu-LICENSE.txt) for the [djvu-rs](https://github.com/matyushkin/djvu-rs) decoder in its Resources directory.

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
