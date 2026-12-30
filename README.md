# ReadRichards

<img src="assets/ReadRichards.png" width="128" alt="ReadRichards app icon">

ReadRichards is a native reader for documents, ebooks (EPUB, MOBI and AZW3) and comics for **Apple Silicon Macs running macOS 14 Sonoma or later**. Open a local file for a single session or add it to your Library to pick up where you left off. Your files stay in their original locations.

<a href="https://buymeacoffee.com/ebolax" target="_blank">
  <img src="https://cdn.buymeacoffee.com/buttons/v2/default-yellow.png" alt="Buy Me A Coffee" height="45">
</a>
<p></p>

[Features](#features) · [Install with Homebrew](#install-with-homebrew) · [First launch and Gatekeeper](#first-launch-and-gatekeeper) · [Getting started](#getting-started) · [Supported formats](#supported-formats) · [EPUB books](#epub-books) · [MOBI books](#mobi-books) · [AZW3 books](#azw3-books) · [Library](#library) · [Reading modes](#reading-modes) · [Keyboard and mouse](#keyboard-and-mouse) · [Appearance and language](#appearance-and-language) · [Build and run](#build-and-run)

## Features

- **Twelve file formats** — Read PDF, DOC, DOCX, ODT, EPUB, MOBI, AZW3, RTF and TXT documents, or open CBZ, CBR and CB7 comics without unpacking them.
- **Drag and drop** — Drop files from Finder onto Library to add them, or drop one file onto Reader to open it without adding it.
- **Personal library** — Browse covers, search by filename or path, mark favorites and hide books from the main collection.
- **Automatic resume** — Return to the last page you read in each Library book, even after restarting the app.
- **Four reading modes** — View single pages or two-page spreads, or scroll continuously up and down or side to side.
- **Manga and wide pages** — Read right to left, remove gaps between pages and split or rotate wide artwork.
- **Text search and selection** — Find and select text in PDFs, Word documents, ODT, EPUB, MOBI, AZW3, RTF and TXT files. Apple’s Live Text can also recognize text in some scanned PDFs.
- **Reading controls** — Turn pages with the keyboard, pan and zoom with the mouse, or fit pages to the window.
- **Appearance and language** — Choose a light or dark theme, change the interface font and switch between English, Turkish, German, Spanish and French.

## Install with Homebrew

ReadRichards is available through Homebrew for macOS on Apple Silicon.

**Optional:** To [trust only the ReadRichards cask](https://docs.brew.sh/Tap-Trust)
before installing it, run this command. You can skip this step because the install
command below already grants the same trust.

```bash
brew tap ebolax/tap
brew trust ebolax/tap
brew install --cask readrichards
```

To install ReadRichards:

```bash
brew install --cask ebolax/tap/readrichards
```

To upgrade to the latest available release:

```bash
brew upgrade --cask ebolax/tap/readrichards
```

To uninstall:

```bash
brew uninstall --cask ebolax/tap/readrichards
```

## First launch and Gatekeeper

The [packaging script](scripts/build.sh) signs `ReadRichards.app` with an ad hoc signature and skips Apple notarization. Gatekeeper may block the first launch of a downloaded copy.

1. If you downloaded the DMG, open it and drag **ReadRichards** onto the **Applications** shortcut. For the ZIP, extract it and move `ReadRichards.app` to **Applications**. If you installed with Homebrew, skip this step.
2. Open **ReadRichards** from **Applications** in Finder. If it opens, you're done.
3. If macOS says it cannot verify the developer or check the app for malicious software, dismiss the alert. Continue only if you trust the source and are sure the app is intact.
4. Go to **System Settings → Privacy & Security**. Under **Security**, find the notice for ReadRichards and click **Open Anyway**.
5. Authenticate if prompted and confirm **Open**. macOS remembers the exception for this copy of ReadRichards.

**If macOS says the app is damaged or will harm your Mac, stop.** Do not override that warning. See Apple’s [Safely open apps on your Mac](https://support.apple.com/en-us/102445) for guidance.

### Terminal alternative

For a trusted copy that triggered only the verification warning in step 3, you can remove the quarantine attribute from ReadRichards and its contents, then open the app again in Finder.

```sh
xattr -dr com.apple.quarantine "/Applications/ReadRichards.app"
```

If you installed ReadRichards elsewhere, use the full path to `ReadRichards.app`. This command does not verify, sign or notarize the app.

[![ReadRichards Library](screenshot3.png)](screenshot3.png)

## Getting started

ReadRichards opens to **Home**. Choose how you want to read a document.

- **Open Document (⌘O)** opens one file immediately. Opening a file from Finder works the same way. If the file is already in your Library, Reader resumes at the saved page. Otherwise, you can read it without creating a Library entry.
- **Add to Library (⇧⌘O)** adds one or more files without opening them. Double-click a cover to start reading. ReadRichards saves your page automatically.
- **Add to Library** in Reader saves the open document and your current page. Use it if you decide to keep reading a file you opened with ⌘O.

You can also drag files from Finder. Drop one or more documents onto **Library** to add them without opening them. In **Reader**, drop a single document to replace the current one. A book already in your Library resumes at its saved page. An unlisted file stays out of the Library unless you click **Add to Library**. Dropping multiple files onto Reader leaves the current document open.

Press **Esc** to return to your Library. If the document search field has focus, the first **Esc** returns focus to the document. Closing the main window quits the app.

For example, open a comic with ⌘O, turn to page 3 and click **Add to Library**. Press Esc, then double-click its cover. Reader opens on page 3.

[![ReadRichards Reader](screenshot1.png)](screenshot1.png)

## Supported formats

You can read one local, unencrypted document at a time. All twelve formats support the four [reading modes](#reading-modes), cover thumbnails and saved progress in the Library.

| Format | What to expect |
| --- | --- |
| **PDF** | Search and select text. Copying depends on the document’s permissions. Apple’s Live Text may also recognize text in scanned pages. |
| **DOC, DOCX** | Read Word documents without installing Microsoft Word. Older RTF documents saved with a `.doc` extension also open directly. |
| **ODT** | Read OpenDocument Text (`.odt`) files without installing LibreOffice. Search, select and copy text while keeping the original file unchanged. |
| **EPUB** | Read DRM-free ebooks in chapter order, search across chapters and select text. See [EPUB books](#epub-books) for layout details. |
| **MOBI** | Read classic DRM-free Mobipocket books with text and embedded images. See [MOBI books](#mobi-books) for compatibility. |
| **AZW3** | Read DRM-free Kindle Format 8 books with embedded raster images. See [AZW3 books](#azw3-books) for compatibility. |
| **RTF** | Read formatted text, including older RTF files with Turkish characters. |
| **TXT** | A fixed-width font preserves indentation and displays markup literally. Use UTF-8 (with or without a byte order mark) or UTF-16 with a byte order mark. |
| **CBZ, CBR, CB7** | Read comics in ZIP, RAR or 7-Zip archives without unpacking them. Pages are images, so text search, selection and copying are unavailable. |

### Page layout for Word, ODT, RTF and TXT files

ReadRichards uses macOS TextKit to lay out DOC, DOCX, ODT, RTF and TXT files on A4 pages. Zooming or resizing the window keeps page numbers stable. Page breaks and fonts may differ from the original application. Complex tables, fields, charts and embedded objects may change or be omitted.

### EPUB books

Open a DRM-free `.epub` file with **⌘O** or drop it onto Reader. To save your place, click **Add to Library** while reading. You can also drop the book directly onto Library and double-click its cover to start reading.

ReadRichards uses its own Rust layout engine for EPUB. It follows the book’s reading order and lays out UTF-8 XHTML chapters with headings, paragraphs and embedded raster images. The engine uses `cosmic-text` for text shaping and line breaks and Swash for drawing glyphs. The Library cover shows the first rendered page.

Pages keep their A4 dimensions as you zoom or resize the window. Drag across text and press **⌘C** to copy it. **⌘A** selects the current page when the book has focus.

**Returning to a book opened in an earlier version?** The Library saves a page number. The new engine can break lines and pages differently, so the same page number may show a different passage. Use **⌘F** to find a phrase near your previous position.

**Try it with [sample.epub](samples/sample.epub).** Press **⌘F**, type `artificial intelligence` and press Return. The match takes you to the last chapter. You can select and copy text from any chapter.

**Compatibility** — ReadRichards handles named characters such as `&ldquo;` and `&rdquo;` in EPUB 2 books locally. It skips supplementary chapters marked as non-linear, ignores scripts and remote resources, and uses a simplified layout that may differ from the publisher’s CSS or fixed page design.

**Import limits** — The archive can contain up to 20,000 entries and be up to 512 MiB. The reader can load up to 128 MiB of decompressed resources, with limits of 8 MiB per chapter and 32 MiB per embedded image.

### MOBI books

Open a classic DRM-free `.mobi` file with **⌘O** or drop it onto the Library to save your progress. MOBI and EPUB share the same Rust layout engine. ReadRichards keeps headings, paragraphs, explicit page breaks and embedded raster images. The Library uses the embedded cover when available and falls back to the first rendered page.

**Try it with [sample.mobi](samples/sample.mobi).** Search for `declaração dos direitos humanos` with **⌘F** to jump to the Portuguese text. Drag across a line and press **⌘C** to copy it.

**Compatibility** — Classic MOBI text can be uncompressed or PalmDOC-compressed and encoded in UTF-8 or Windows-1252. The reader uses the classic section of compatible hybrid books. For standalone Kindle Format 8 books, see [AZW3 books](#azw3-books). HUFF/CDIC compression and encrypted books are unsupported. The reader ignores scripts and external images. Original fonts and styling may differ.

**Import limits** — Files can be up to 256 MiB, with up to 16 million bytes of decompressed markup and 8 million bytes of extracted text. Each embedded image can be up to 32 MiB.

### AZW3 books

Open a DRM-free `.azw3` file with **⌘O** or drop it onto the Library to save your progress. ReadRichards reconstructs each chapter from the Kindle Format 8 (KF8) indexes, resolves embedded raster images and starts each section on a new page. AZW3 shares the Rust layout engine with EPUB and MOBI.

**Try it with [sample.azw3](samples/sample.azw3).** Press **⌘F** and search for `Alice's Evidence` to reach Chapter XII of *Alice’s Adventures in Wonderland*.

**Compatibility** — ReadRichards supports standalone KF8 books with indexed UTF-8 text, either uncompressed or compressed with PalmDOC. The [MOBI import limits](#mobi-books) also apply. The reader uses simplified formatting and skips publisher stylesheets, embedded fonts and scripts. DRM, HUFF/CDIC compression and fixed-layout rendering are unsupported.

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

The grid shows **24 books per page**. Scroll to see the remaining rows. When there are more than 24 results, use **Next** and **Previous** to move between pages.

Select a cover to see the full title, reading progress, last opened date and file location. Right-click a cover or title to act on that book, even when another book is selected.

[![ReadRichards Library](screenshot4.png)](screenshot4.png)

### Manage your books

- **Add to Favorites** marks a book for quick access.
- **Hide** keeps a book out of the other collections while preserving its progress and favorite status. Choose **Unhide** in Hidden to bring it back.
- **Reveal in Finder** shows the original file.
- **Remove from Library…** asks for confirmation, then clears the book’s progress, flags and cached cover. **The file stays on disk.** Adding it again starts a new reading history.

ReadRichards identifies each book by its file path. Two files with the same name in different folders have separate reading histories. Adding a file again at the same path preserves its existing progress. When you add several files, ReadRichards skips duplicates and reports any files it couldn’t open.

If a file moves, its entry shows **File unavailable**. Restore the file to its original location to keep its history. Adding it from the new location creates a separate entry.

## Reader

### Reading modes

Choose a mode in the toolbar or in **Reader Settings**. Use the page slider or press **⌘L** to jump to a specific page.

| Mode | How it works |
| --- | --- |
| **Single page** | Read one page at a time. If a page fits vertically, scrolling turns the page immediately. |
| **Spreads** | Read the cover alone, then pages 2–3, 4–5 and so on. Wide pages stand alone and pairing resumes afterward. |
| **Horizontal** | Read a continuous row of pages. Scroll down to advance, scroll up to go back or swipe horizontally on a trackpad. |
| **Continuous** | Scroll vertically through the document. This is the default mode. |

**For manga**, try **Horizontal** with **Direction → Right to left** and **Fit → Smart**. Page 1 starts on the right. Scroll down to bring page 2 into view from the left. Turn off **Page gap** for a seamless row.

**For enlarged pages**, use the wheel to read down the page in Single page or Spreads. Once you reach the bottom, scroll again to advance. Scroll up at the top to go back. You can also use the navigation keys to turn pages directly.

### Keyboard and mouse

| Action | Shortcut or control |
| --- | --- |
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
| **Direction** | Auto follows the PDF’s reading direction when available and otherwise starts on the left. Choose **Right to left** to reverse the page order in Spreads and Horizontal, the slider and the toolbar arrows. |
| **Fit** | Smart fits the page height in Horizontal, the width in Continuous and the full page or spread in paginated modes. Choose **Page**, **Width** or **Height** to override it. |
| **Zoom** | Zoom from 25% to 500% relative to the selected fit. |
| **Trim margins** | Enlarge the page slightly to reduce visible margins. |
| **Wide pages** | Keep the full page, split it into two reading steps or rotate it clockwise. |
| **Page number** | Show or hide the current page, spread or half-page indicator. |
| **Keep screen awake** | Prevent display sleep while reading. Returning to Library lets the display sleep normally. |

### Text search and Live Text

Press **⌘F** in a PDF, DOC, DOCX, ODT, EPUB, MOBI, AZW3, RTF or TXT document, enter a word or phrase and press Return. Search ignores case and highlights matches. The search field keeps focus so you can edit your query, press **Return** again for the next match or **⇧Return** for the previous one. Keypad Enter works the same way.

With ten matches, the counter starts at `1 / 10`. Press **⇧Return** to wrap to `10 / 10`, then **Return** to go back to `1 / 10`. In PDFs, a plus sign after the result count means the search is still running.

Press **Esc** to return focus to the document. Your search text and highlights stay visible. **⌘G** and **⇧⌘G** still move between matches. Press **Esc** again to return to the Library.

**Live Text is available only in PDFs.** Depending on the scan, you may be able to search for a printed word even when the page has no embedded text. In DOC, DOCX, ODT, EPUB, MOBI, AZW3, RTF and TXT files, search covers only imported text. For example, a word in an ODT paragraph is searchable, but the same word inside an embedded image is not.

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
- **`library.sqlite3`** stores file paths, reading progress, favorites and hidden status. Your files stay in their original locations.

## Build and run

ReadRichards uses Rust, AppKit and PDFKit. Install Xcode developer tools and native ARM64 Rust 1.101 or later. Both the Cargo package and executable are named `readrichards`. The [Cargo configuration](.cargo/config.toml) targets `aarch64-apple-darwin` and sets the minimum macOS version to 14.0. Run these commands from the repository root.

```sh
cargo run --locked --bin readrichards
cargo run --locked --bin readrichards -- "/path/to/document.pdf"
```

The first command opens Library Home. The second registers the supplied document and opens Reader. To read an unlisted document without registering it, open it from Finder or use ⌘O.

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

The [AppKit smoke test](src/smoke.rs) requires a graphical macOS session and uses generated PDFs, temporary copies of the Word, ODT, EPUB, MOBI, AZW3, RTF, TXT and comic samples, settings and a database. The invalid-file test can produce a Core Graphics warning even when the test passes.

### Sample documents

The [samples/](samples/) folder contains documents for manual testing. Press **⌘O** and choose [sample.pdf](samples/sample.pdf), [sample.doc](samples/sample.doc), [sample.docx](samples/sample.docx), [sample.odt](samples/sample.odt), [sample.epub](samples/sample.epub), [sample.mobi](samples/sample.mobi), [sample.azw3](samples/sample.azw3), [sample.rtf](samples/sample.rtf), [sample.txt](samples/sample.txt), [sample.cbz](samples/sample.cbz), [sample.cbr](samples/sample.cbr) or [sample.cb7](samples/sample.cb7) to try Reader without adding the file to your Library. Each comic sample contains four pages.

### Interface translations

The [English](locales/en.json), [Turkish](locales/tr.json), [German](locales/de.json), [Spanish](locales/es.json) and [French](locales/fr.json) translations are bundled with the app. When editing them, keep the same keys and named placeholders such as `{page}` and `{total}`. Run `cargo test --locked` to check all five catalogs, then rebuild the app.

To add a language, translate a copy of the English catalog in `locales/`, add its display name to each catalog and register it in [src/i18n.rs](src/i18n.rs). Test the language switch in both Library and Reader in [src/smoke.rs](src/smoke.rs).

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

## Publish a GitHub release

Use [release.sh](scripts/release.sh) from a clean `main` checkout with push access to `ebolax/ReadRichards`. Authenticate the GitHub CLI with `gh auth login` and run the [development checks](#development-checks) first. Review third-party licenses before publishing.

**Running this command publishes a release.** For example, to publish version 0.4.4, run `./scripts/release.sh 0.4.4`. To build local packages only, use `./scripts/build.sh`.

The script accepts a stable `X.Y.Z` version. If the version changes, it updates and commits `Cargo.toml` and `Cargo.lock`. It then builds the ARM64 packages, pushes `main` and the `vX.Y.Z` tag atomically to `origin`, and publishes the DMG and ZIP as the latest GitHub release. The release uses the same ad hoc signature as the local build.

For 0.x releases, GitHub generates the release notes. Starting with 1.0.0, add and commit one non-empty `## X.Y.Z` section in `CHANGELOG.md` before running the script. If a push or upload fails, check GitHub for an existing release before retrying. The script can reuse a tag pointing to the same commit.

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
