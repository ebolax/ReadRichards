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
    pub(crate) fn check_language_controls(&self) {
        let c = &self.ivars().controls;
        assert_eq!(self.page(), 2);
        assert_eq!(c.add.title(), ns("library.add"));
        assert_eq!(c.search.placeholderString().unwrap(), ns("reader.search"));
        assert_eq!(
            c.sidebar.mode.titleOfSelectedItem().unwrap(),
            ns("reader.continuous")
        );
        for width in [560., 740., 890.] {
            c.resize_header(width);
            assert_eq!(
                c.home.title(),
                ns(if width < 890. {
                    "reader.escape"
                } else {
                    "reader.back"
                })
            );
            assert!(c.search.frame().size.width >= 50.);
        }
        c.resize_header(
            c.home
                .window()
                .unwrap()
                .contentView()
                .unwrap()
                .bounds()
                .size
                .width,
        );
    }

    pub(crate) fn check_unlisted(&self) {
        self.check_reset(1);
        assert!(self.ivars().progress.get().is_none());
        let c = &self.ivars().controls;
        assert!(!c.add.isHidden());
        let width = c
            .home
            .window()
            .unwrap()
            .contentView()
            .unwrap()
            .bounds()
            .size
            .width;
        for size in [560., 740., 890., width] {
            c.resize_header(size);
            assert!(c.home.frame().origin.x + c.home.frame().size.width <= c.add.frame().origin.x);
            assert!(
                c.add.frame().origin.x + c.add.frame().size.width
                    <= c.sidebar.mode.frame().origin.x
            );
            assert!(c.search.frame().size.width >= 50.);
        }
        self.go(2);
        assert_eq!(self.page(), 2);
    }

    pub(crate) fn check_add_current(&self) {
        let s = self.ivars();
        let storage = s.storage.get().unwrap();
        assert!(storage.entries().unwrap().is_empty());
        unsafe {
            s.controls.add.performClick(None);
        }
        assert!(s.controls.add.isHidden());
        assert_eq!(self.page(), 2);
        storage.check_saved(2);
        self.go(3);
        storage.check_saved(3);
    }

    pub(crate) fn check_return_to_first(&self) {
        assert!(self.ivars().controls.add.isHidden());
        self.go(1);
    }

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
        assert!(self.ivars().controls.add.isHidden());
        let app = objc2_app_kit::NSApplication::sharedApplication(self.mtm());
        let send =
            |action| assert!(unsafe { app.sendAction_to_from(action, Some(self), Some(self)) });
        let s = self.ivars();
        let c = &s.controls;
        let width = c
            .home
            .window()
            .unwrap()
            .contentView()
            .unwrap()
            .bounds()
            .size
            .width;
        for (size, title) in [(560., "Esc"), (740., "Back to Library (Esc)")] {
            c.resize_header(size);
            assert_eq!(c.home.title().to_string(), title);
            assert!(
                c.home.frame().origin.x + c.home.frame().size.width
                    <= c.sidebar.mode.frame().origin.x
            );
            assert!(c.search.frame().size.width > 0.);
        }
        c.resize_header(width);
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
        let press = |code, key: &str| {
            use objc2_app_kit::NSEventModifierFlags as Flags;
            let flags = if (123..=126).contains(&code) {
                Flags::Function | Flags::NumericPad
            } else {
                Flags::Function
            };
            crate::smoke::press_key(&app, &window, &NSString::from_str(key), flags, code);
        };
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
        self.go(1);
        for (code, key, expected) in [
            (123, "\u{f702}", 1), // Left at the first page
            (124, "\u{f703}", 2), // Right
            (125, "\u{f701}", 3), // Down
            (121, "\u{f72d}", 3), // Page Down at the last page
            (126, "\u{f700}", 2), // Up
            (116, "\u{f72c}", 1), // Page Up
            (121, "\u{f72d}", 2),
            (123, "\u{f702}", 1),
        ] {
            press(code, key);
            assert_eq!(self.page(), expected, "key code {code}");
        }
        self.check_mouse(view);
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
        press(124, "\u{f703}");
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
            press(125, "\u{f701}");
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
        press(121, "\u{f72d}");
        wait_for(|| self.page() == 2);
        press(116, "\u{f72c}");
        wait_for(|| self.page() == 1);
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
        press(123, "\u{f702}");
        assert_eq!(self.page(), 2);
        c.page.setStringValue(ns_string!("99"));
        send(sel!(submitPage:));
        assert_eq!(c.page.stringValue().to_string(), "2");
        c.page.setStringValue(ns_string!("1"));
        send(sel!(submitPage:));
        wait_for(|| self.page() == 1);

        send(sel!(focusSearch:));
        assert!(c.search.currentEditor().is_some());
        press(124, "\u{f703}");
        assert_eq!(self.page(), 1);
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

impl Reader {
    fn check_mouse(&self, view: &PDFView) {
        use objc2_app_kit::{NSEvent, NSEventModifierFlags as Flags, NSEventType as Event};
        use objc2_core_graphics::{
            CGEvent, CGEventFlags, CGEventType, CGMouseButton, CGScrollEventUnit,
        };
        use objc2_foundation::NSPoint;
        let s = self.ivars();
        let window = view.window().unwrap();
        let original = s.prefs.get();
        self.configure(Preferences {
            mode: Mode::Single,
            fit: layout::Fit::Page,
            zoom: 300,
            ..Default::default()
        });
        self.go(1);
        let size = view.bounds().size;
        let point = NSPoint::new(size.width * 0.45, size.height * 0.4);
        let at = view.convertPoint_toView(point, None);
        let left = |kind, location, flags| {
            NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                kind,location,flags,0.,window.windowNumber(),None,1,1,1.).unwrap()
        };
        // Construct local fixture events only. Never post them to the system.
        let event = |raw: &CGEvent, flags| {
            CGEvent::set_flags(Some(raw), flags);
            CGEvent::set_location(Some(raw), NSPoint::new(0., 0.));
            let origin = NSEvent::eventWithCGEvent(raw).unwrap().locationInWindow();
            CGEvent::set_location(Some(raw), NSPoint::new(at.x - origin.x, origin.y - at.y));
            NSEvent::eventWithCGEvent(raw).unwrap()
        };
        let wheel = |delta, flags| {
            let raw =
                CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Line, 1, delta, 0, 0)
                    .unwrap();
            event(&raw, flags)
        };
        let middle = |kind| {
            let raw = CGEvent::new_mouse_event(None, kind, at, CGMouseButton::Center).unwrap();
            event(&raw, CGEventFlags::MaskCommand)
        };
        assert!(!self.handle_mouse(&left(Event::LeftMouseDown, at, Flags::empty())));
        assert!(!self.handle_mouse(&left(
            Event::LeftMouseDown,
            NSPoint::new(40., 10.),
            Flags::Command
        )));
        assert!(!self.handle_mouse(&wheel(1, CGEventFlags::empty())));
        let page = unsafe { view.currentPage().unwrap() };
        // Start away from scroll limits so both axes can move the full drag distance.
        let doc = unsafe { view.documentView().unwrap() };
        let visible = doc.visibleRect();
        let bounds = doc.bounds();
        doc.scrollPoint(NSPoint::new(
            (bounds.size.width - visible.size.width) / 2.,
            (bounds.size.height - visible.size.height) / 2.,
        ));
        let anchor = unsafe { view.convertPoint_toPage(point, &page) };
        let scale = unsafe { view.scaleFactor() };
        let zoom_in = wheel(1, CGEventFlags::MaskCommand);
        window.sendEvent(&zoom_in);
        assert!(
            s.prefs.get().zoom > 300,
            "wheel at {:?}, expected {at:?}",
            zoom_in.locationInWindow()
        );
        assert!(unsafe { view.scaleFactor() } > scale);
        let after = unsafe { view.convertPoint_fromPage(anchor, &page) };
        assert!(
            (after.x - point.x).abs() < 2. && (after.y - point.y).abs() < 2.,
            "{point:?} -> {after:?}"
        );
        window.sendEvent(&wheel(-1, CGEventFlags::MaskCommand));
        assert_eq!(s.prefs.get().zoom, 300);
        wait_for(|| s.storage.get().unwrap().reader_preferences().unwrap().zoom == 300);
        let before = unsafe { view.convertPoint_fromPage(anchor, &page) };
        window.sendEvent(&left(Event::LeftMouseDown, at, Flags::Command));
        let drag = NSPoint::new(at.x - 36., at.y + 28.);
        window.sendEvent(&left(Event::LeftMouseDragged, drag, Flags::Command));
        window.sendEvent(&left(Event::LeftMouseUp, drag, Flags::empty()));
        let moved = unsafe { view.convertPoint_fromPage(anchor, &page) };
        assert!(
            (moved.x - before.x + 36.).abs() < 2. && (moved.y - before.y - 28.).abs() < 2.,
            "{before:?} -> {moved:?}"
        );
        assert!(!self.handle_mouse(&left(Event::LeftMouseDragged, drag, Flags::empty())));
        for (delta, limit) in [(4, 500), (-4, 25)] {
            for _ in 0..6 {
                window.sendEvent(&wheel(delta, CGEventFlags::MaskCommand));
            }
            assert_eq!(s.prefs.get().zoom, limit);
        }
        for mode in [Mode::Single, Mode::Continuous, Mode::Spreads, Mode::Focus] {
            self.configure(Preferences {
                mode,
                zoom: 175,
                ..Default::default()
            });
            self.go(2);
            window.sendEvent(&middle(CGEventType::OtherMouseDown));
            window.sendEvent(&middle(CGEventType::OtherMouseUp));
            let prefs = s.prefs.get();
            assert_eq!(prefs.mode, mode);
            assert_eq!(prefs.fit, layout::Fit::Page);
            if mode != Mode::Focus {
                assert_eq!(prefs.zoom, 100);
            }
            assert_eq!(
                s.storage.get().unwrap().reader_preferences().unwrap(),
                prefs
            );
            let last = if mode == Mode::Spreads { 2 } else { 1 };
            for i in 1..=last {
                let sheet = unsafe {
                    let page = view.document().unwrap().pageAtIndex(i).unwrap();
                    view.convertRect_fromPage(
                        page.boundsForBox(objc2_pdf_kit::PDFDisplayBox::CropBox),
                        &page,
                    )
                };
                assert!(
                    sheet.origin.x >= -1.
                        && sheet.origin.y >= -1.
                        && sheet.origin.x + sheet.size.width <= size.width + 1.
                        && sheet.origin.y + sheet.size.height <= size.height + 1.,
                    "{mode:?}: {sheet:?} in {size:?}"
                );
            }
        }
        self.go(1);
        self.configure(original);
        self.save_preferences();
    }
    pub(crate) fn check_mixed_fit(&self) {
        let s = self.ivars();
        let view = s.document.view().downcast_ref::<PDFView>().unwrap();
        self.toggle_settings(sel!(toggleSettings:), self);
        let check_fit = || {
            NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.01));
            // SAFETY: The test document is attached to the main-thread PDFView.
            unsafe {
                let doc = view.documentView().unwrap();
                let scroll = doc.enclosingScrollView().unwrap();
                let size = doc.frame().size;
                let viewport = scroll.bounds().size;
                let expected = (viewport.width / size.width).min(viewport.height / size.height);
                assert!(view.scaleFactor() * size.width <= viewport.width);
                assert!(view.scaleFactor() * size.height <= viewport.height);
                assert_eq!(scroll.contentSize(), viewport);
                let visible = doc.visibleRect().size;
                assert!(visible.width >= size.width - 0.01 && visible.height >= size.height - 0.01);
                assert!((view.scaleFactor() - expected).abs() < 0.0001);
                view.scaleFactor()
            }
        };
        for mode in [Mode::Single, Mode::Spreads] {
            for fit in [layout::Fit::Page, layout::Fit::Smart] {
                let prefs = Preferences {
                    mode,
                    fit,
                    spacing: mode == Mode::Spreads,
                    ..Default::default()
                };
                self.configure(Preferences { zoom: 200, ..prefs });
                self.go(1);
                self.configure(prefs);
                check_fit();
                for page in [2, 3, 2, 1] {
                    self.turn(page > self.page());
                    assert_eq!(self.page(), page);
                    let scale = check_fit();
                    for _ in 0..2 {
                        self.configure(prefs);
                        assert_eq!(check_fit(), scale);
                    }
                }
            }
        }
    }
}
