use super::*;
use objc2::sel;
use objc2_foundation::NSStringCompareOptions;
use objc2_foundation::{NSDate, NSRunLoop};
use objc2_pdf_kit::PDFView;
use std::time::{Duration, Instant};

#[track_caller]
fn wait_for(ready: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(4);
    while !ready() {
        assert!(Instant::now() < deadline, "Timed out waiting for PDFKit");
        NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.01));
    }
}

impl Reader {
    pub(crate) fn check_home(&self) {
        unsafe {
            self.ivars().controls.home.performClick(None);
        }
    }

    pub(crate) fn check_reset(&self, page: usize) {
        let s = self.ivars();
        assert_eq!(self.page(), page);
        assert!(s.document.match_count() == 0);
        assert_eq!(s.controls.search.stringValue().length(), 0);
        assert_eq!(s.controls.previous.isEnabled(), page > 1);
    }

    pub(crate) fn check_controls(&self) {
        self.check_reset(1);
        let app = objc2_app_kit::NSApplication::sharedApplication(self.mtm());
        let send =
            |action| assert!(unsafe { app.sendAction_to_from(action, Some(self), Some(self)) });
        let s = self.ivars();
        let c = &s.controls;
        let view = s.document.view().downcast_ref::<PDFView>().unwrap();
        let document = unsafe { view.document().unwrap() };
        send(sel!(toggleSettings:));
        assert!(!c.sidebar.scroll.isHidden());
        let root = unsafe { view.superview().unwrap() };
        assert_eq!(
            view.frame().size.width,
            root.bounds().size.width - sidebar::WIDTH
        );
        c.sidebar.check_inputs(self);
        let window = view.window().unwrap();
        let original = root.bounds().size;
        window.setContentSize(objc2_foundation::NSSize::new(560., 360.));
        assert_eq!(view.frame().size.width, 560. - sidebar::WIDTH);
        assert!(c.search.frame().size.width > 0.);
        window.setContentSize(original);
        send(sel!(toggleSettings:));
        assert_eq!(view.frame().size.width, root.bounds().size.width);
        let mut prefs = Preferences {
            mode: Mode::Single,
            fit: layout::Fit::Height,
            gap: 24,
            ..Default::default()
        };
        self.configure(prefs);
        let height_scale = unsafe { view.scaleFactor() };
        assert_eq!(unsafe { view.pageBreakMargins().top }, 12.);
        prefs.fit = layout::Fit::Width;
        self.configure(prefs);
        assert!(unsafe { view.scaleFactor() } > height_scale);
        prefs.fit = layout::Fit::Page;
        prefs.trim = true;
        self.configure(prefs);
        assert!((unsafe { view.scaleFactor() } / height_scale - 1.035).abs() < 0.01);
        // Turn the cover into a landscape sheet in the disposable document.
        let cover = unsafe { document.pageAtIndex(0).unwrap() };
        unsafe {
            cover.setRotation(90);
            view.layoutDocumentView();
        }
        assert!(s.document.wide(1));
        self.configure(Preferences {
            mode: Mode::Single,
            wide: Wide::Split,
            ..Default::default()
        });
        send(sel!(nextPage:));
        assert_eq!((self.page(), s.step.get()), (1, 1));
        self.configure(Preferences {
            mode: Mode::Single,
            wide: Wide::Rotate,
            ..Default::default()
        });
        assert_eq!(unsafe { cover.rotation() }, 180);
        self.configure(Preferences::default());
        assert_eq!(unsafe { cover.rotation() }, 90);
        unsafe {
            cover.setRotation(0);
            view.layoutDocumentView();
        }
        self.go(1);
        c.slider.setDoubleValue(2.);
        send(sel!(scrub:));
        assert_eq!(self.page(), 2);
        self.configure(Preferences {
            mode: Mode::Spreads,
            direction: Direction::Rtl,
            ..Default::default()
        });
        assert_eq!(
            unsafe { view.displayMode() },
            objc2_pdf_kit::PDFDisplayMode::TwoUp
        );
        assert!(unsafe { view.displaysRTL() });
        assert!(!c.next.isEnabled());
        send(sel!(previousPage:));
        assert_eq!(self.page(), 1);
        assert_eq!(c.slider.doubleValue(), 3.);
        send(sel!(nextPage:));
        assert_eq!(self.layout(self.page()).page, 2);
        self.configure(Preferences {
            mode: Mode::Focus,
            ..Default::default()
        });
        self.go(1);
        let origin = || unsafe {
            view.convertRect_fromPage(
                cover.boundsForBox(objc2_pdf_kit::PDFDisplayBox::CropBox),
                &cover,
            )
            .origin
        };
        let first = origin();
        for step in 1..=3 {
            send(sel!(nextPage:));
            assert_eq!((self.page(), s.step.get()), (1, step));
            if step == 1 {
                assert!(origin().x < first.x);
            }
            if step == 2 {
                assert_ne!(origin().y, first.y);
            }
        }
        send(sel!(nextPage:));
        assert_eq!((self.page(), s.step.get()), (2, 0));
        send(sel!(previousPage:));
        assert_eq!((self.page(), s.step.get()), (1, 3));
        self.configure(Preferences {
            mode: Mode::Continuous,
            spacing: false,
            numbers: false,
            ..Default::default()
        });
        assert!(c.badge.isHidden());
        assert!(!unsafe { view.displaysPageBreaks() });
        assert_eq!(
            unsafe { view.displayMode() },
            objc2_pdf_kit::PDFDisplayMode::SinglePageContinuous
        );
        self.configure(Preferences::default());
        self.go(1);
        unsafe { c.next.performClick(None) };
        wait_for(|| self.page() == 2);
        assert_eq!(c.page.stringValue().to_string(), "2");
        send(sel!(lastPage:));
        wait_for(|| self.page() == 3);
        assert!(!c.next.isEnabled());
        send(sel!(previousPage:));
        wait_for(|| self.page() == 2);
        send(sel!(focusPage:));
        assert!(c.page.currentEditor().is_some());
        c.page.setStringValue(ns_string!("99"));
        send(sel!(submitPage:));
        assert_eq!(c.page.stringValue().to_string(), "2");
        c.page.setStringValue(ns_string!("1"));
        send(sel!(submitPage:));
        wait_for(|| self.page() == 1);

        send(sel!(focusSearch:));
        assert!(c.search.currentEditor().is_some());
        let search = |text: &str| {
            c.search.setStringValue(&NSString::from_str(text));
            send(sel!(submitSearch:));
        };
        search("reader");
        wait_for(|| !s.document.searching());
        // AppKit can emit more than one text run per label on some macOS versions.
        let text = unsafe { document.string().unwrap() }.to_string();
        let total = text.to_lowercase().matches("reader").count();
        assert!(total >= 2);
        assert_eq!(c.status.stringValue().to_string(), format!("1 / {total}"));
        let selected = || unsafe {
            view.currentSelection()
                .unwrap()
                .string()
                .unwrap()
                .to_string()
        };
        assert_eq!(selected(), "reader");
        assert_eq!(
            unsafe { view.highlightedSelections().unwrap().count() },
            total
        );
        send(sel!(previousMatch:));
        assert_eq!(selected(), "READER");
        wait_for(|| self.page() == 3);
        send(sel!(nextMatch:));
        assert_eq!(selected(), "reader");
        send(sel!(previousMatch:));
        assert_eq!(selected(), "READER");
        search("never found");
        wait_for(|| !s.document.searching());
        assert_eq!(c.status.stringValue().to_string(), "No matches");
        assert!(!c.forward.isEnabled());
        assert!(!c.back.isEnabled());
        search("alpha");
        search("Ağustos");
        wait_for(|| !s.document.searching());
        assert_eq!(selected(), "Ağustos");
        send(sel!(clearSearch:));
        assert!(unsafe { view.currentSelection() }.is_none());
        assert_eq!(c.status.stringValue().length(), 0);
        send(sel!(firstPage:));
        wait_for(|| self.page() == 1);
        send(sel!(selectPageText:));
        assert!(selected().contains("Alpha reader"));
        assert!(!selected().contains("Beta"));
        // Simulate a selection made by dragging in the native PDFView.
        unsafe {
            let hit = document
                .findString_withOptions(ns_string!("Alpha"), NSStringCompareOptions::empty())
                .firstObject()
                .unwrap();
            view.setCurrentSelection(Some(&hit));
        }
        send(sel!(findSelection:));
        wait_for(|| !s.document.searching());
        assert_eq!(c.search.stringValue().to_string(), "Alpha");
        search("reader");
        self.go(2);
        wait_for(|| self.page() == 2);
    }
}

// A second backend exercises shared controls without PDFKit or a text layer.
struct Pages {
    view: Retained<NSView>,
    page: Cell<usize>,
}

impl DocumentReader for Pages {
    fn layout(&self, l: layout::Layout) {
        self.go(l.page);
    }
    fn view(&self) -> &NSView {
        &self.view
    }
    fn page_count(&self) -> usize {
        2
    }
    fn page(&self) -> usize {
        self.page.get()
    }
    fn go(&self, page: usize) {
        assert!((1..=2).contains(&page));
        self.page.set(page);
    }
}

impl Reader {
    pub(crate) fn check_image_pages(window: &NSWindow, url: &NSURL) {
        let pages = Pages {
            view: NSView::initWithFrame(
                NSView::alloc(window.mtm()),
                window.contentView().unwrap().bounds(),
            ),
            page: Cell::new(1),
        };
        let reader = Self::install(window, url, Box::new(pages));
        let c = &reader.ivars().controls;
        assert!(!reader.capabilities().selection);
        assert!(!c.search.isEnabled() && !c.back.isEnabled() && !c.forward.isEnabled());
        reader.go(0);
        assert_eq!(reader.page(), 1);
        unsafe { c.next.performClick(None) };
        reader.go(3);
        assert_eq!(reader.page(), 2);
        assert_eq!(c.page.stringValue().to_string(), "2");
        assert!(!c.next.isEnabled());
        unsafe { c.previous.performClick(None) };
        assert_eq!(reader.page(), 1);
        reader.detach();
    }
}
