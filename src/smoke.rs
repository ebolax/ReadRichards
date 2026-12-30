use super::*;
use objc2::{AnyThread, MainThreadOnly};
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType, NSTextField};
use objc2_foundation::ns_string;

use objc2_pdf_kit::PDFDocument;

fn press_escape(app: &NSApplication, window: &NSWindow) {
    let escape = ns_string!("\u{1b}");
    let file = app
        .mainMenu()
        .unwrap()
        .itemArray()
        .to_vec()
        .into_iter()
        .filter_map(|item| item.submenu())
        .find(|menu| &*menu.title() == ns_string!("File"))
        .expect("File submenu");
    let back = file.itemWithTitle(ns_string!("Back to Library")).unwrap();
    assert_eq!(&*back.keyEquivalent(), escape);
    assert!(back.keyEquivalentModifierMask().is_empty());
    press_key(app, window, escape, NSEventModifierFlags::empty(), 53);
}

pub(crate) fn press_key(
    app: &NSApplication,
    window: &NSWindow,
    key: &NSString,
    flags: NSEventModifierFlags,
    code: u16,
) {
    app.sendEvent(&key_event(window, key, flags, code));
}

fn key_event(
    window: &NSWindow,
    key: &NSString,
    flags: NSEventModifierFlags,
    code: u16,
) -> Retained<NSEvent> {
    NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
        NSEventType::KeyDown,
        objc2_foundation::NSPoint::new(0., 0.),
        flags,
        0.,
        window.windowNumber(),
        None,
        key,
        key,
        false,
        code,
    ).unwrap()
}

fn check_appearance(app: &NSApplication, delegate: &Delegate, window: &NSWindow) {
    use objc2_app_kit::NSAppearanceCustomization;
    use settings::Theme;
    let menu = app
        .mainMenu()
        .unwrap()
        .itemAtIndex(0)
        .unwrap()
        .submenu()
        .unwrap();
    let item = menu.itemWithTitle(ns_string!("Settings…")).unwrap();
    assert_eq!(&*item.keyEquivalent(), ns_string!(","));
    assert_eq!(item.action(), Some(objc2::sel!(showSettings:)));
    assert_eq!(
        item.keyEquivalentModifierMask(),
        NSEventModifierFlags::Command
    );
    let event = key_event(window, ns_string!(","), NSEventModifierFlags::Command, 43);
    assert!(app.mainMenu().unwrap().performKeyEquivalent(&event));
    let settings = delegate.ivars().settings.get().unwrap();
    let panel = &settings.panel;
    assert!(panel.isVisible());
    let choice = &settings.theme;
    assert_eq!(choice.selectedSegment(), 0);
    for theme in [Theme::Light, Theme::Dark, Theme::System] {
        choice.setSelectedSegment(theme as isize);
        // SAFETY: Dispatch the control’s installed action to its live delegate.
        assert!(unsafe { choice.sendAction_to(choice.action(), choice.target().as_deref()) });
        assert_eq!(delegate.ivars().storage.theme().unwrap(), theme);
        if theme == Theme::System {
            assert!(app.appearance().is_none());
        } else {
            let expected = if theme == Theme::Light {
                "NSAppearanceNameAqua"
            } else {
                "NSAppearanceNameDarkAqua"
            };
            assert_eq!(window.effectiveAppearance().name().to_string(), expected);
            assert_eq!(panel.effectiveAppearance().name().to_string(), expected);
        }
    }
    use crate::fonts::{Typeface, Weight};
    let font = &settings.font;
    assert_eq!(font.indexOfSelectedItem(), Typeface::System.index());
    for (face, label) in Typeface::OPTIONS
        .into_iter()
        .chain([(Typeface::System, "System")])
    {
        font.selectItemAtIndex(face.index());
        assert_eq!(font.titleOfSelectedItem().unwrap().to_string(), label);
        // SAFETY: Dispatch the installed font action to the application delegate.
        assert!(unsafe { font.sendAction_to(font.action(), font.target().as_deref()) });
        assert_eq!(delegate.ivars().storage.typeface().unwrap(), face);
        let mut names = std::collections::HashSet::new();
        for weight in [
            Weight::Regular,
            Weight::Medium,
            Weight::SemiBold,
            Weight::Bold,
            Weight::ExtraBold,
        ] {
            let f = delegate.ivars().fonts.get(weight, 13);
            let family = f.familyName().unwrap().to_string();
            match face {
                Typeface::System => assert_eq!(
                    family,
                    objc2_app_kit::NSFont::systemFontOfSize(13.)
                        .familyName()
                        .unwrap()
                        .to_string()
                ),
                Typeface::Rounded => assert!(family.contains("Rounded")),
                _ => assert_eq!(family, label),
            }
            assert!(
                names.insert(f.fontName().to_string()),
                "Repeated weight for {label}"
            );
        }
        assert_eq!(
            font.font().unwrap().fontName(),
            delegate.ivars().fonts.get(Weight::SemiBold, 13).fontName()
        );
    }
    assert_eq!(
        settings.language.indexOfSelectedItem(),
        i18n::Language::En as isize
    );
    check_language(delegate, i18n::Language::System);
    for (language, file_menu) in [
        (i18n::Language::Tr, "Dosya"),
        (i18n::Language::De, "Ablage"),
        (i18n::Language::Es, "Archivo"),
        (i18n::Language::Fr, "Fichier"),
    ] {
        check_language(delegate, language);
        assert_eq!(i18n::t("menu.file"), file_menu);
        if let Some(reader) = delegate.ivars().reader.borrow().as_ref() {
            reader.check_reset(2);
            assert_eq!(window.subtitle(), NSString::from_str(&i18n::pages(3)));
            reader.check_language_controls();
        } else {
            assert_eq!(window.subtitle(), i18n::ns("library.title"));
        }
    }
    check_language(delegate, i18n::Language::En);
    if let Some(reader) = delegate.ivars().reader.borrow().as_ref() {
        reader.check_language_controls();
    }
    panel.performClose(None);
    assert!(!panel.isVisible());
    assert!(window.isVisible());
}

pub(super) fn check_language(delegate: &Delegate, language: i18n::Language) {
    let settings = delegate.ivars().settings.get().unwrap();
    let choice = &settings.language;
    choice.selectItemAtIndex(language as isize);
    // SAFETY: Dispatch the installed action while the delegate owns the panel.
    assert!(unsafe { choice.sendAction_to(choice.action(), choice.target().as_deref()) });
    assert_eq!(delegate.ivars().storage.language().unwrap(), language);
    assert_eq!(settings.panel.title(), i18n::ns("settings.title"));
    let menu = NSApplication::sharedApplication(delegate.mtm())
        .mainMenu()
        .unwrap();
    assert_eq!(
        menu.itemAtIndex(1).unwrap().submenu().unwrap().title(),
        i18n::ns("menu.file")
    );
    if language != i18n::Language::System {
        assert_eq!(
            i18n::t("menu.file") == "File",
            language == i18n::Language::En
        );
    }
}

pub(super) fn run(app: &NSApplication, delegate: &Delegate) {
    crate::i18n::check_catalogs();
    Storage::check_storage().unwrap();
    let window = delegate.ivars().window.get().expect("AppKit launched");
    assert!(app.mainMenu().unwrap().numberOfItems() >= 4);
    assert_eq!(window.title().to_string(), "ReadRichards");
    check_appearance(app, delegate, window);

    let dir = tempfile::tempdir().unwrap();
    let url = NSURL::from_file_path(dir.path().join("Sample document.pdf")).unwrap();
    let make_pdf = |url: &NSURL, pages: &[(&str, f64, f64)]| {
        // SAFETY: Build a local multi-page fixture on the AppKit thread.
        unsafe {
            let doc = PDFDocument::new();
            for (index, &(text, width, height)) in pages.iter().enumerate() {
                let label = NSTextField::labelWithString(&NSString::from_str(text), delegate.mtm());
                label.setFrame(crate::window::rect(0., 0., width, height));
                let data = label.dataWithPDFInsideRect(label.bounds());
                let source = PDFDocument::initWithData(PDFDocument::alloc(), &data).unwrap();
                doc.insertPage_atIndex(&source.pageAtIndex(0).unwrap(), index);
            }
            assert!(doc.writeToURL(url));
        }
    };
    make_pdf(
        &url,
        &["Alpha reader", "Ağustos", "Beta READER"].map(|text| (text, 440., 600.)),
    );
    assert!(delegate.open_with_policy(&url, LibraryPolicy::ExistingOnly));
    let direct = delegate.ivars().reader.borrow().clone().unwrap();
    direct.check_unlisted();
    check_appearance(app, delegate, window);
    assert!(unsafe { app.sendAction_to_from(objc2::sel!(focusSearch:), Some(&direct), None) });
    press_escape(app, window);
    assert!(delegate.ivars().reader.borrow().is_some());
    press_escape(app, window);
    assert!(delegate.ivars().reader.borrow().is_none());
    let storage = &delegate.ivars().storage;
    assert!(storage.entries().unwrap().is_empty());
    assert_eq!(
        storage
            .last_directory()
            .unwrap()
            .unwrap()
            .canonicalize()
            .unwrap(),
        dir.path().canonicalize().unwrap()
    );
    Reader::check_image_pages(window, &url);
    let path = url.path().unwrap();
    let cold = Delegate::new(delegate.mtm(), Storage::open(dir.path()).unwrap());
    // SAFETY: Exercise the same application delegate selector as Finder.
    let finder_open = |target: &Delegate| -> bool {
        unsafe { msg_send![target, application: app, openFile: &*path] }
    };
    assert!(finder_open(&cold));
    assert!(matches!(
        cold.ivars().pending.borrow().as_ref(),
        Some((_, LibraryPolicy::ExistingOnly))
    ));
    assert!(finder_open(delegate));
    let unlisted = delegate.ivars().reader.borrow().clone().unwrap();
    unlisted.check_unlisted();
    unlisted.check_add_current();
    press_escape(app, window);
    assert!(finder_open(delegate));
    let resumed = delegate.ivars().reader.borrow().clone().unwrap();
    resumed.check_reset(3);
    resumed.check_return_to_first();
    assert!(delegate.open(&url));
    assert_eq!(window.title().to_string(), "Sample document.pdf");
    assert_eq!(window.subtitle().to_string(), "3 pages");
    delegate.ivars().storage.check_saved(1);
    let reader = delegate.ivars().reader.borrow().clone().unwrap();
    reader.check_controls();

    let missing = NSURL::from_file_path(dir.path().join("missing.pdf")).unwrap();
    let before = window.contentView().unwrap();
    assert!(Reader::open(window, &missing).is_err());
    delegate.ivars().storage.check_saved(2);
    assert!(std::ptr::eq(&*window.contentView().unwrap(), &*before));
    assert!(delegate.open_with_policy(&url, LibraryPolicy::ExistingOnly));
    delegate
        .ivars()
        .reader
        .borrow()
        .as_ref()
        .unwrap()
        .check_reset(2);
    delegate.ivars().storage.check_saved(2);
    let directory = delegate
        .open_panel()
        .directoryURL()
        .unwrap()
        .to_file_path()
        .unwrap();
    assert_eq!(
        directory.canonicalize().unwrap(),
        dir.path().canonicalize().unwrap()
    );
    press_escape(app, window);
    assert!(delegate.ivars().reader.borrow().is_none());
    assert_eq!(window.title().to_string(), "ReadRichards");
    delegate.ivars().storage.check_saved(2);
    library::check_library(delegate);
    for n in 0..24 {
        let path = dir.path().join(format!("Unavailable item {n}.pdf"));
        delegate.ivars().storage.open_document(&path, 3).unwrap();
    }
    delegate
        .ivars()
        .storage
        .open_document(&dir.path().join("Unavailable extra.pdf"), 3)
        .unwrap();
    delegate.show_library();
    library::check_paging(delegate);
    library::check_import(delegate, &url);

    let mixed = NSURL::from_file_path(dir.path().join("Mixed.pdf")).unwrap();
    make_pdf(
        &mixed,
        &[
            ("Cover", 440., 600.),
            ("Landscape", 720., 490.),
            // At 448 points, (448 / 3423) * 3423 rounds above the viewport.
            ("Tall", 2381., 3423.),
            ("Short", 520., 690.),
        ],
    );
    assert!(delegate.open_with_policy(&mixed, LibraryPolicy::ExistingOnly));
    let reader = delegate.ivars().reader.borrow().clone().unwrap();
    reader.check_mixed_fit();
    press_escape(app, window);
    check_comics(app, delegate, window, dir.path());
    check_text_documents(app, delegate, window, dir.path());
    library::check_clear(delegate, &url);
    file_drop::check(delegate, &url);
    println!(
        "AppKit smoke test passed: DjVu, DOC, DOCX, ODT, EPUB, MOBI, AZW3, FB2, RTF, TXT, CBZ, CBR, CB7, Settings, interface fonts and live language switching, last document folder, reader settings, horizontal scrolling, spreads, wide sheets, library, file drops, Escape, direct open, arrow and paging keys, mouse pan, zoom and mixed-size page fit, multi-PDF import, context menus, removal and cancellation, filters, favorites, hidden items, covers, navigation, selection, search, replacement, failed open, JSON settings and SQLite resume."
    );
}

fn check_comics(
    app: &NSApplication,
    delegate: &Delegate,
    window: &NSWindow,
    dir: &std::path::Path,
) {
    for panel in [delegate.open_panel(), delegate.add_panel()] {
        let types = panel.allowedContentTypes().to_vec();
        assert_eq!(types.len(), 14);
        for extension in ["mobi", "azw3", "fb2", "djvu"] {
            assert!(types.iter().any(|ty| {
                ty.preferredFilenameExtension()
                    .is_some_and(|ext| ext.to_string() == extension)
            }));
        }
        for id in [
            "org.oasis-open.opendocument.text",
            "org.idpf.epub-container",
            "public.rtf",
            "public.plain-text",
            "com.microsoft.word.doc",
            "org.openxmlformats.wordprocessingml.document",
        ] {
            assert!(
                types.iter().any(|ty| ty.identifier().to_string() == id),
                "{types:?}"
            );
        }
    }
    let mut urls = Vec::new();
    for ext in ["cbz", "cbr", "cb7"] {
        let path = dir.join(format!("Book.{}", ext.to_ascii_uppercase()));
        std::fs::copy(format!("samples/sample.{ext}"), &path).unwrap();
        let url = NSURL::from_file_path(&path).unwrap();
        assert_eq!(reader::page_count(&url), Ok(4), "{ext}");
        let cover = reader::cover(&url).unwrap();
        assert!(cover.isValid() && cover.size().width <= 240. && cover.size().height <= 320.);
        urls.push(url);
    }
    let bad = dir.join("Bad.cbz");
    std::fs::write(&bad, b"not an archive").unwrap();
    let invalid = NSURL::from_file_path(bad).unwrap();
    urls.push(invalid.clone());
    let batch = NSArray::from_retained_slice(&urls);
    let (added, failed) = delegate.add_documents(&batch).unwrap();
    assert_eq!((added, failed.len()), (3, 1));
    assert_eq!(delegate.add_documents(&batch).unwrap().0, 0);
    for url in &urls[..3] {
        assert!(delegate.open_with_policy(url, LibraryPolicy::ExistingOnly));
        let reader = delegate.ivars().reader.borrow().clone().unwrap();
        reader.check_comic();
        assert!(Reader::open(window, &invalid).is_err());
        reader.check_reset(3);
        press_escape(app, window);
        assert!(delegate.open(url));
        delegate
            .ivars()
            .reader
            .borrow()
            .as_ref()
            .unwrap()
            .check_horizontal_resume();
        press_escape(app, window);
    }
}

fn check_text_documents(
    app: &NSApplication,
    delegate: &Delegate,
    window: &NSWindow,
    dir: &std::path::Path,
) {
    // Older RTF writers append a NUL after CRLF and may use a .doc suffix.
    for ext in ["doc", "rtf"] {
        let path = dir.join(format!("Legacy.{ext}"));
        let url = NSURL::from_file_path(&path).unwrap();
        let data = b"{\\rtf1\\ansi\\ansicpg1254 test \\'fd\\'fe\\'f0}\r\n\0";
        std::fs::write(&path, data).unwrap();
        assert_eq!(reader::page_count(&url), Ok(1));
        assert!(reader::cover(&url).is_some());
        assert!(delegate.open_with_policy(&url, LibraryPolicy::ExistingOnly));
        delegate
            .ivars()
            .reader
            .borrow()
            .as_ref()
            .unwrap()
            .check_literal_text("test \u{131}\u{15f}\u{11f}");
        press_escape(app, window);
        assert_eq!(std::fs::read(&path).unwrap(), data);
        std::fs::write(&path, b"{\\rtf1\\ansi incomplete\r\n\0").unwrap();
        assert!(reader::page_count(&url).is_err());
    }
    let txt = std::fs::read_to_string("samples/sample.txt").unwrap();
    let sample = dir.join("Example.txt");
    std::fs::write(&sample, &txt).unwrap();
    let url = NSURL::from_file_path(&sample).unwrap();
    assert_eq!(reader::page_count(&url), Ok(1));
    assert!(delegate.open_with_policy(&url, LibraryPolicy::ExistingOnly));
    delegate
        .ivars()
        .reader
        .borrow()
        .as_ref()
        .unwrap()
        .check_literal_text(&txt);
    press_escape(app, window);
    let unicode = "İstanbul — déjà vu 📖\r\n\t### <b>Text</b>";
    let mut le = vec![0xff, 0xfe];
    let mut be = vec![0xfe, 0xff];
    le.extend(unicode.encode_utf16().flat_map(u16::to_le_bytes));
    be.extend(unicode.encode_utf16().flat_map(u16::to_be_bytes));
    for bytes in [format!("\u{feff}{unicode}").into_bytes(), le, be] {
        std::fs::write(&sample, bytes).unwrap();
        assert!(delegate.open_with_policy(&url, LibraryPolicy::ExistingOnly));
        delegate
            .ivars()
            .reader
            .borrow()
            .as_ref()
            .unwrap()
            .check_literal_text(unicode);
        press_escape(app, window);
    }
    for invalid in [
        &b""[..],
        b" \r\n\t",
        b"abc\0def",
        b"\xff\xfe\x01",
        b"\xff\xfe\x00\xd8",
    ] {
        std::fs::write(&sample, invalid).unwrap();
        assert!(reader::page_count(&url).is_err());
    }
    // DOCX and ODT both have ZIP headers. The selected importer must distinguish them.
    let renamed = dir.join("Renamed.odt");
    std::fs::copy("samples/sample.docx", &renamed).unwrap();
    let renamed = NSURL::from_file_path(renamed).unwrap();
    assert_eq!(
        reader::page_count(&renamed),
        Err(crate::i18n::t("error.odt"))
    );
    assert!(reader::cover(&renamed).is_none());

    for ext in [
        "djvu", "doc", "docx", "odt", "epub", "mobi", "azw3", "fb2", "rtf", "txt",
    ] {
        let path = dir.join(format!("Document.{}", ext.to_ascii_uppercase()));
        let original = if ext == "txt" {
            format!("Lorem ipsum\n{}Lorem ipsum\nid sapien\n", txt.repeat(14)).into_bytes()
        } else {
            std::fs::read(format!("samples/sample.{ext}")).unwrap()
        };
        std::fs::write(&path, &original).unwrap();
        let url = NSURL::from_file_path(&path).unwrap();
        let count = reader::page_count(&url).unwrap();
        if ext == "djvu" {
            assert_eq!(count, 11);
            // Extract the first standalone page without the trailing TXTz chunk.
            let start = original.windows(8).position(|w| w == b"DJVUINFO").unwrap() - 8;
            let length = original[start..]
                .windows(4)
                .position(|w| w == b"TXTz")
                .unwrap();
            let mut scan = b"AT&T".to_vec();
            scan.extend_from_slice(&original[start..start + length]);
            scan[8..12].copy_from_slice(&((length - 8) as u32).to_be_bytes());
            let file = dir.join("Scan.djvu");
            std::fs::write(&file, scan).unwrap();
            let scan = NSURL::from_file_path(file).unwrap();
            assert_eq!(reader::page_count(&scan), Ok(1));
            assert!(delegate.open_with_policy(&scan, LibraryPolicy::ExistingOnly));
            let caps = delegate
                .ivars()
                .reader
                .borrow()
                .as_ref()
                .unwrap()
                .capabilities();
            assert!(!caps.selection && !caps.search);
            press_escape(app, window);
        }
        assert!(count >= 2, "{ext}: {count} pages");
        let cover = reader::cover(&url).unwrap();
        assert!(cover.isValid() && cover.size().height <= 320.);
        assert!(delegate.open_with_policy(&url, LibraryPolicy::ExistingOnly));
        let reader = delegate.ivars().reader.borrow().clone().unwrap();
        reader.check_reset(1);
        assert!(!delegate.ivars().storage.contains_document(&path).unwrap());
        press_escape(app, window);
        let bad = dir.join(format!("Invalid.{ext}"));
        std::fs::write(
            &bad,
            if ext == "txt" {
                &b"\xff\xff"[..]
            } else {
                &original[..64]
            },
        )
        .unwrap();
        let invalid = NSURL::from_file_path(bad).unwrap();
        let batch = NSArray::from_slice(&[&*url, &*invalid]);
        let (added, failed) = delegate.add_documents(&batch).unwrap();
        assert_eq!((added, failed.len()), (1, 1));
        assert!(delegate.open(&url));
        let reader = delegate.ivars().reader.borrow().clone().unwrap();
        reader.check_text_documents(count, ext);
        assert!(Reader::open(window, &invalid).is_err());
        reader.check_reset(2);
        press_escape(app, window);
        assert!(delegate.open_with_policy(&url, LibraryPolicy::ExistingOnly));
        delegate
            .ivars()
            .reader
            .borrow()
            .as_ref()
            .unwrap()
            .check_reset(2);
        press_escape(app, window);
        assert_eq!(std::fs::read(path).unwrap(), original);
    }
}
