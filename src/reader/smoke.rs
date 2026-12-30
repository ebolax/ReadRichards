use super::*;
use objc2::sel;
use objc2_app_kit::NSEvent;
use objc2_core_graphics::{CGEvent, CGEventFlags, CGScrollEventUnit};
use objc2_foundation::NSPoint;
use objc2_foundation::NSStringCompareOptions;
use objc2_foundation::{NSDate, NSRunLoop};
use objc2_pdf_kit::PDFView;

// Construct local fixture events only. Never post them to the system.
fn local_event(raw: &CGEvent, flags: CGEventFlags, at: NSPoint) -> Retained<NSEvent> {
    CGEvent::set_flags(Some(raw), flags);
    CGEvent::set_location(Some(raw), NSPoint::ZERO);
    let origin = NSEvent::eventWithCGEvent(raw).unwrap().locationInWindow();
    CGEvent::set_location(Some(raw), NSPoint::new(at.x - origin.x, origin.y - at.y));
    NSEvent::eventWithCGEvent(raw).unwrap()
}

fn wheel_at(at: NSPoint, delta: i32, flags: CGEventFlags) -> Retained<NSEvent> {
    let raw =
        CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Line, 1, delta, 0, 0).unwrap();
    local_event(&raw, flags, at)
}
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
        let original_pages = [cover.clone(), unsafe { document.pageAtIndex(1).unwrap() }];
        for direction in [Direction::Ltr, Direction::Rtl] {
            self.configure(Preferences {
                mode: Mode::Horizontal,
                direction,
                spacing: false,
                ..Default::default()
            });
            self.go(1);
            assert_eq!(
                unsafe { view.displayDirection() },
                objc2_pdf_kit::PDFDisplayDirection::Horizontal
            );
            let frame = |i: usize| unsafe {
                let sheet = &original_pages[i];
                view.convertRect_fromPage(
                    sheet.boundsForBox(objc2_pdf_kit::PDFDisplayBox::CropBox),
                    sheet,
                )
            };
            let first = frame(0);
            let second = frame(1);
            assert_eq!(self.page(), 1, "{direction:?} {first:?} {second:?}");
            assert!((first.origin.y - second.origin.y).abs() < 1.);
            assert_eq!(
                first.origin.x < second.origin.x,
                direction == Direction::Ltr,
                "{first:?} {second:?}"
            );
            assert!(((first.origin.x - second.origin.x).abs() - first.size.width).abs() < 1.);
            let at = view.convertPoint_toView(NSPoint::new(100., 100.), None);
            window.sendEvent(&wheel_at(at, -1, CGEventFlags::empty()));
            assert_eq!(
                frame(0).origin.x < first.origin.x,
                direction == Direction::Ltr,
                "{first:?} {:?}",
                frame(0)
            );
            assert!((frame(0).origin.x - first.origin.x).abs() > 1.);
            for _ in 0..25 {
                window.sendEvent(&wheel_at(at, -1, CGEventFlags::empty()));
            }
            assert_eq!(
                self.page(),
                3,
                "end {direction:?} {:?} {:?}",
                frame(0),
                frame(1)
            );
            s.storage.get().unwrap().check_saved(3);
            for _ in 0..25 {
                window.sendEvent(&wheel_at(at, 1, CGEventFlags::empty()));
            }
            assert_eq!(
                self.page(),
                1,
                "start {direction:?} {:?} {:?}",
                frame(0),
                frame(1)
            );
            self.go(1);
            press(125, "\u{f701}");
            assert_eq!(
                self.page(),
                2,
                "{direction:?} {:?} {:?}",
                frame(0),
                frame(1)
            );
            send(sel!(nextPage:));
            assert_eq!(self.page(), 3);
            send(sel!(previousPage:));
            assert_eq!(self.page(), 2);
        }
        c.search.setStringValue(ns_string!("Alpha"));
        send(sel!(submitSearch:));
        wait_for(|| !s.document.searching());
        assert_eq!(self.page(), 1);
        s.storage.get().unwrap().check_saved(1);
        assert_eq!(
            unsafe {
                view.currentSelection()
                    .unwrap()
                    .string()
                    .unwrap()
                    .to_string()
            },
            "Alpha"
        );
        send(sel!(clearSearch:));
        self.configure(Preferences {
            mode: Mode::Continuous,
            spacing: false,
            numbers: false,
            ..Default::default()
        });
        assert_eq!(
            unsafe { view.displayDirection() },
            objc2_pdf_kit::PDFDisplayDirection::Vertical
        );
        assert_eq!(unsafe { document.pageAtIndex(0).unwrap() }, cover);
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
        self.check_search_keys("reader");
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
        assert!((1..=2).contains(&l.page));
        self.page.set(l.page);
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
}

impl Reader {
    pub(crate) fn check_image_pages(window: &NSWindow, url: &NSURL) {
        paged::check_archive(window.mtm());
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
        use objc2_app_kit::{NSEventModifierFlags as Flags, NSEventType as Event};
        use objc2_core_graphics::{CGEventType, CGMouseButton};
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
        let wheel = |delta, flags| wheel_at(at, delta, flags);
        let middle = |kind| {
            let raw = CGEvent::new_mouse_event(None, kind, at, CGMouseButton::Center).unwrap();
            local_event(&raw, CGEventFlags::MaskCommand, at)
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
        for mode in [
            Mode::Single,
            Mode::Continuous,
            Mode::Spreads,
            Mode::Horizontal,
        ] {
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
            assert_eq!(prefs.zoom, 100);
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

impl Reader {
    pub(crate) fn check_comic(&self) {
        let s = self.ivars();
        assert_eq!(s.document.page_count(), 4);
        assert!(!self.capabilities().selection && !self.capabilities().search);
        assert!(!s.controls.search.isEnabled());
        let scroll = s
            .document
            .view()
            .downcast_ref::<objc2_app_kit::NSScrollView>()
            .unwrap();
        let window = scroll.window().unwrap();
        self.configure(Preferences {
            mode: Mode::Single,
            ..Preferences::default()
        });
        self.go(1);
        scroll.display();
        crate::smoke::press_key(
            &objc2_app_kit::NSApplication::sharedApplication(self.mtm()),
            &window,
            objc2_foundation::ns_string!("\u{f703}"),
            objc2_app_kit::NSEventModifierFlags::empty(),
            124,
        );
        self.check_reset(2);
        let at = scroll.convertPoint_toView(NSPoint::new(100., 100.), None);
        let wheel = |delta| wheel_at(at, delta, CGEventFlags::empty());
        let up = wheel(1);
        let down = wheel(-1);
        assert!(!self.handle_mouse(&wheel_at(at, -1, CGEventFlags::MaskShift)));
        assert!(!self.handle_mouse(&wheel_at(NSPoint::new(40., 10.), -1, CGEventFlags::empty())));
        window.sendEvent(&up);
        self.check_reset(1);
        window.sendEvent(&up);
        self.check_reset(1);
        window.sendEvent(&down);
        self.check_reset(2);
        self.go(4);
        window.sendEvent(&down);
        self.check_reset(4);

        self.configure(Preferences {
            mode: Mode::Single,
            zoom: 300,
            ..Default::default()
        });
        self.go(1);
        let canvas = scroll.documentView().unwrap();
        let bottom = || canvas.bounds().size.height - canvas.visibleRect().size.height;
        assert!(bottom() > 1.);
        window.sendEvent(&down);
        assert!(canvas.visibleRect().origin.y < bottom());
        assert!(canvas.visibleRect().origin.y > 0.);
        self.check_reset(1);
        canvas.scrollPoint(NSPoint::new(0., bottom() - 1.));
        window.sendEvent(&down);
        self.check_reset(1);
        assert!((canvas.visibleRect().origin.y - bottom()).abs() < 1.);
        window.sendEvent(&down);
        self.check_reset(2);
        assert!(canvas.visibleRect().origin.y.abs() < 1.);
        window.sendEvent(&up);
        self.check_reset(1);
        assert!((canvas.visibleRect().origin.y - bottom()).abs() < 1.);
        window.sendEvent(&up);
        assert!(canvas.visibleRect().origin.y < bottom());
        self.check_reset(1);
        self.go(2);
        for direction in [Direction::Ltr, Direction::Rtl] {
            self.configure(Preferences {
                mode: Mode::Horizontal,
                direction,
                spacing: false,
                ..Default::default()
            });
            self.go(1);
            let x = || canvas.visibleRect().origin.x;
            let initial = x();
            assert!(canvas.bounds().size.width > canvas.visibleRect().size.width);
            assert!(bottom().abs() < 1.);
            window.sendEvent(&down);
            assert_eq!(x() > initial, direction == Direction::Ltr);
            assert!((x() - initial).abs() > 1.);
            for _ in 0..100 {
                window.sendEvent(&down);
            }
            self.check_reset(4);
            for _ in 0..100 {
                window.sendEvent(&up);
            }
            self.check_reset(1);
            self.turn(true);
            self.check_reset(2);
        }
        self.configure(Preferences {
            mode: Mode::Spreads,
            direction: Direction::Rtl,
            ..Preferences::default()
        });
        window.sendEvent(&down);
        assert_eq!(self.page(), if self.layout(2).pair { 4 } else { 3 });
        self.configure(Preferences {
            spacing: false,
            ..Preferences::default()
        });
        self.go(1);
        assert!(!self.handle_mouse(&up));
        let clip = scroll.contentView();
        let mut bounds = clip.bounds();
        bounds.origin.y = scroll.documentView().unwrap().frame().size.height;
        clip.scrollToPoint(clip.constrainBoundsRect(bounds).origin);
        assert_eq!(self.page(), 4);
        self.go(3);
        assert!(
            s.document
                .zoom_at(objc2_foundation::NSPoint::new(150., 150.), 1.15)
        );
        self.configure(Preferences {
            mode: Mode::Horizontal,
            direction: Direction::Rtl,
            ..Default::default()
        });
        self.save_preferences();
        self.check_horizontal_resume();
    }
    pub(crate) fn check_horizontal_resume(&self) {
        assert_eq!(self.ivars().prefs.get().mode, Mode::Horizontal);
        assert!(self.rtl());
        self.check_reset(3);
    }
}

impl Reader {
    pub(crate) fn check_literal_text(&self, expected: &str) {
        let doc = &self.ivars().document;
        assert!(doc.select_page_text());
        assert_eq!(doc.selected_text().as_deref(), Some(expected));
    }

    fn check_search_keys(&self, query: &str) {
        use objc2_app_kit::{NSApplication, NSEventModifierFlags as Flags};
        let s = self.ivars();
        let field = &s.controls.search;
        let window = field.window().unwrap();
        let app = NSApplication::sharedApplication(self.mtm());
        let press = |key: &str, flags, code| {
            crate::smoke::press_key(&app, &window, &NSString::from_str(key), flags, code);
        };
        // Exercise the live field editor, including edits after a failed search.
        field.setStringValue(&NSString::from_str("zzzzzzzzzz"));
        press("f", Flags::Command, 3);
        for _ in 0..2 {
            press("\r", Flags::empty(), 36);
            wait_for(|| !s.document.searching());
            assert_eq!(s.document.match_count(), 0);
            assert!(field.currentEditor().is_some());
        }
        press("f", Flags::Command, 3);
        let editor = field.currentEditor().unwrap();
        editor.replaceCharactersInRange_withString(
            editor.selectedRange(),
            &NSString::from_str(query),
        );
        press("\r", Flags::empty(), 36);
        wait_for(|| !s.document.searching());
        let total = s.document.match_count();
        assert!(total >= 2);
        let check = |position| {
            assert!(
                field.currentEditor().is_some(),
                "lost focus on {query} result {position}"
            );
            assert_eq!(field.stringValue().to_string(), query);
            assert_eq!(
                s.controls.status.stringValue().to_string(),
                format!("{position} / {total}")
            );
        };
        check(1);
        press("\r", Flags::empty(), 36);
        check(2);
        press("\r", Flags::Shift, 36);
        check(1);
        press("\r", Flags::Shift, 36);
        check(total);
        press("\u{3}", Flags::NumericPad, 76);
        check(1);
        press("g", Flags::Command, 5);
        check(2);
        press("G", Flags::Command | Flags::Shift, 5);
        check(1);
        press("\u{1b}", Flags::empty(), 53);
        assert!(field.currentEditor().is_none());
        assert!(s.document.view().window().is_some());
        assert_eq!(field.stringValue().to_string(), query);
        assert_eq!(s.document.match_count(), total);
    }

    pub(crate) fn check_text_documents(&self, count: usize, format: &str) {
        let s = self.ivars();
        let doc = &s.document;
        assert!(doc.capabilities().selection && doc.capabilities().search);
        assert!(s.controls.search.isEnabled());
        assert_eq!(doc.page_count(), count);
        self.configure(Preferences {
            mode: Mode::Single,
            ..Default::default()
        });
        self.go(1);
        doc.view().display();
        assert!(doc.select_page_text());
        let (first, repeated, late) = if matches!(format, "azw3" | "fb2") {
            (
                "Alice's Adventures In Wonderland",
                "ALICE",
                "alice's evidence",
            )
        } else if format == "djvu" {
            ("Executive Orders", "EXECUTIVE", "proclamations")
        } else if format == "mobi" {
            ("Around the", "LANGUAGES", "declaração dos direitos humanos")
        } else if format == "epub" {
            (
                "The Complete Guide to Digital Formats",
                "FORMATS",
                "artificial intelligence",
            )
        } else {
            ("Lorem ipsum", "LOREM", "id sapien")
        };
        assert!(doc.selected_text().unwrap().contains(first));
        if matches!(format, "epub" | "mobi" | "azw3" | "fb2") {
            paged::check_canvas_selection(doc.focus_view(), first);
        } else if format == "djvu" {
            paged::check_canvas_selection(doc.focus_view(), "Executive");
        }
        let window = doc.view().window().unwrap();
        crate::smoke::press_key(
            &objc2_app_kit::NSApplication::sharedApplication(self.mtm()),
            &window,
            objc2_foundation::ns_string!("\u{f703}"),
            objc2_app_kit::NSEventModifierFlags::empty(),
            124,
        );
        self.check_reset(2);
        self.go(1);
        let query = |text: &str| {
            s.controls.search.setStringValue(&NSString::from_str(text));
            self.find(false);
        };
        self.check_search_keys(repeated);
        assert!(doc.match_count() > 1);
        assert_eq!(
            doc.selected_text().unwrap().to_lowercase(),
            repeated.to_lowercase()
        );
        query(late);
        assert_eq!(doc.selected_text().unwrap().to_lowercase(), late);
        assert!(self.page() > 1);
        query("");
        assert!(doc.selected_text().is_none());
        for mode in [
            Mode::Continuous,
            Mode::Horizontal,
            Mode::Spreads,
            Mode::Single,
        ] {
            self.configure(Preferences {
                mode,
                zoom: 125,
                ..Default::default()
            });
            self.go(1);
            self.turn(true);
            self.check_reset(2);
            doc.view().display();
            assert!(doc.select_page_text());
            assert!(!doc.selected_text().unwrap().is_empty());
        }
        self.configure(Preferences::default());
        self.go(2);
        self.save_preferences();
    }
}
