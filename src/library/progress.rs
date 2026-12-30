//! Keep batch imports modal while AppKit validates each document on the main thread.
use super::{Delegate, Weight, label, rect, t};
use objc2::{DefinedClass, MainThreadOnly, rc::Retained};
use objc2_app_kit::{
    NSApplication, NSBackingStoreType, NSModalSession, NSPanel, NSProgressIndicator,
    NSTextAlignment, NSTextField, NSWindowStyleMask, NSWindowTitleVisibility,
};
use objc2_foundation::{NSPoint, NSString, NSURL, ns_string};

pub(super) struct ImportProgress {
    panel: Retained<NSPanel>,
    session: NSModalSession,
    file: Retained<NSTextField>,
    counter: Retained<NSTextField>,
    bar: Retained<NSProgressIndicator>,
    total: usize,
}

impl ImportProgress {
    pub(super) fn new(d: &Delegate, total: usize) -> Option<Self> {
        if total < 2 {
            return None;
        }
        let parent = d.ivars().window.get()?;
        let mtm = d.mtm();
        let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
            NSPanel::alloc(mtm),
            rect(0., 0., 400., 110.),
            NSWindowStyleMask::Titled | NSWindowStyleMask::FullSizeContentView,
            NSBackingStoreType::Buffered,
            false,
        );
        panel.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        panel.setTitlebarAppearsTransparent(true);
        panel.setHidesOnDeactivate(false);
        let center = parent.frame().mid();
        panel.setFrameOrigin(NSPoint::new(center.x - 200., center.y - 55.));
        let root = panel.contentView()?;
        label(
            d,
            &root,
            rect(22., 68., 250., 22.),
            t("library.importing"),
            14,
            Weight::SemiBold,
        );
        let counter = label(d, &root, rect(272., 68., 106., 22.), "", 13, Weight::Medium);
        counter.setAlignment(NSTextAlignment::Right);
        let bar = NSProgressIndicator::initWithFrame(
            NSProgressIndicator::alloc(mtm),
            rect(22., 46., 356., 16.),
        );
        bar.setIndeterminate(false);
        bar.setMaxValue(total as f64);
        root.addSubview(&bar);
        let file = label(d, &root, rect(22., 17., 356., 20.), "", 12, Weight::Regular);
        let session = NSApplication::sharedApplication(mtm).beginModalSessionForWindow(&panel);
        Some(Self {
            panel,
            session,
            file,
            counter,
            bar,
            total,
        })
    }

    pub(super) fn update(&self, index: usize, url: &NSURL) {
        self.file
            .setStringValue(url.lastPathComponent().as_deref().unwrap_or(ns_string!("")));
        self.counter.setStringValue(&NSString::from_str(&format!(
            "{} / {}",
            index + 1,
            self.total
        )));
        // The counter identifies the current file. The bar counts completed checks.
        self.display(index);
    }

    pub(super) fn finish_checks(&self) {
        self.file.setStringValue(ns_string!(""));
        self.display(self.total);
    }

    fn display(&self, completed: usize) {
        self.bar.setDoubleValue(completed as f64);
        // SAFETY: The session remains active until Drop, with no Library borrow held.
        unsafe {
            NSApplication::sharedApplication(self.panel.mtm()).runModalSession(self.session);
        }
        self.panel.displayIfNeeded();
    }
}

impl Drop for ImportProgress {
    fn drop(&mut self) {
        // SAFETY: End the session exactly once, including on SQLite errors.
        unsafe {
            NSApplication::sharedApplication(self.panel.mtm()).endModalSession(self.session);
        }
        self.panel.orderOut(None);
    }
}

#[cfg(test)]
pub(super) fn check(d: &Delegate, urls: &[Retained<NSURL>]) {
    assert!(ImportProgress::new(d, 1).is_none());
    let progress = ImportProgress::new(d, urls.len()).unwrap();
    progress.update(0, &urls[0]);
    assert!(progress.panel.isVisible());
    assert_eq!(progress.counter.stringValue().to_string(), "1 / 3");
    progress.update(1, &urls[1]);
    assert_eq!(progress.file.stringValue().to_string(), "İkinci kitap.pdf");
    assert_eq!(progress.bar.doubleValue(), 1.);
    progress.update(2, &urls[2]);
    assert_eq!(progress.counter.stringValue().to_string(), "3 / 3");
    progress.finish_checks();
    assert_eq!(progress.bar.doubleValue(), progress.bar.maxValue());
}
