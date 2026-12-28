use super::*;
use objc2::{AnyThread, MainThreadOnly};
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType, NSTextField};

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
    let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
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
    ).unwrap();
    app.sendEvent(&event);
}

pub(super) fn run(app: &NSApplication, delegate: &Delegate) {
    Storage::check_storage().unwrap();
    let window = delegate.ivars().window.get().expect("AppKit launched");
    assert!(app.mainMenu().unwrap().numberOfItems() >= 4);
    assert_eq!(window.title().to_string(), "ReadRichards");

    let dir = tempfile::tempdir().unwrap();
    let url = NSURL::from_file_path(dir.path().join("Sample document.pdf")).unwrap();
    // SAFETY: Build a local multi-page fixture on the AppKit thread.
    unsafe {
        let doc = PDFDocument::new();
        for (index, text) in ["Alpha reader", "Ağustos", "Beta READER"]
            .iter()
            .enumerate()
        {
            let label = NSTextField::labelWithString(&NSString::from_str(text), delegate.mtm());
            label.setFrame(crate::window::rect(0., 0., 440., 600.));
            let data = label.dataWithPDFInsideRect(label.bounds());
            let source = PDFDocument::initWithData(PDFDocument::alloc(), &data).unwrap();
            doc.insertPage_atIndex(&source.pageAtIndex(0).unwrap(), index);
        }
        assert!(doc.writeToURL(&url));
    }
    assert!(delegate.open_with_policy(&url, LibraryPolicy::ExistingOnly));
    let direct = delegate.ivars().reader.borrow().clone().unwrap();
    direct.check_unlisted();
    assert!(unsafe { app.sendAction_to_from(objc2::sel!(focusSearch:), Some(&direct), None) });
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
    for n in 0..13 {
        let path = dir.path().join(format!("Unavailable {n}.pdf"));
        delegate.ivars().storage.open_document(&path, 3).unwrap();
    }
    delegate.show_library();
    library::check_paging(delegate);
    library::check_import(delegate, &url);

    println!(
        "AppKit smoke test passed: last document folder, reader settings, focus regions, spreads, wide sheets, library, Escape, direct open, arrow and paging keys, mouse pan, zoom and fit, multi-PDF import, context menus, removal and cancellation, filters, favorites, hidden items, covers, navigation, selection, search, replacement, failed open, JSON settings and SQLite resume."
    );
}
