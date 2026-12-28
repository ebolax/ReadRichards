use super::*;
use objc2::{AnyThread, MainThreadOnly};
use objc2_app_kit::NSTextField;
use objc2_pdf_kit::PDFDocument;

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
    Reader::check_image_pages(window, &url);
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
    assert!(delegate.open(&url));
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
    let reopened = delegate.ivars().reader.borrow().clone().unwrap();
    reopened.check_home();
    assert!(delegate.ivars().reader.borrow().is_none());
    assert_eq!(window.title().to_string(), "ReadRichards");
    delegate.ivars().storage.check_saved(2);
    println!(
        "AppKit smoke test passed: last document folder, reader settings, focus regions, spreads, wide sheets, welcome, navigation, selection, search, replacement, failed open, JSON settings and SQLite resume."
    );
}
