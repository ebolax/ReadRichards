use super::{Reader, sidebar::Sidebar};
use crate::{
    fonts::{Fonts, Weight},
    window::rect,
};
use objc2::{MainThreadOnly, rc::Retained, runtime::Sel, sel};
use objc2_app_kit::{
    NSAutoresizingMaskOptions as Mask, NSButton, NSColor, NSControl, NSImage, NSSearchField,
    NSSlider, NSTextAlignment, NSTextField, NSView,
};
use objc2_foundation::{NSString, ns_string};

pub(super) const HEIGHT: f64 = 46.;

pub(super) struct Controls {
    pub sidebar: Sidebar,
    pub slider: Retained<NSSlider>,
    pub badge: Retained<NSTextField>,
    count: Retained<NSTextField>,
    pub home: Retained<NSButton>,
    pub add: Retained<NSButton>,
    pub page: Retained<NSTextField>,
    pub previous: Retained<NSButton>,
    pub next: Retained<NSButton>,
    pub search: Retained<NSSearchField>,
    pub status: Retained<NSTextField>,
    pub back: Retained<NSButton>,
    pub forward: Retained<NSButton>,
}

impl Controls {
    pub fn new(root: &NSView, count: usize) -> Self {
        let mtm = root.mtm();
        let size = root.bounds().size;
        let width = size.width;
        let bar = NSView::initWithFrame(
            NSView::alloc(mtm),
            rect(0., size.height - HEIGHT, width, HEIGHT),
        );
        bar.setAutoresizingMask(Mask::ViewWidthSizable | Mask::ViewMinYMargin);
        root.addSubview(&bar);

        let bottom = NSView::initWithFrame(NSView::alloc(mtm), rect(0., 0., width, HEIGHT));
        bottom.setAutoresizingMask(Mask::ViewWidthSizable);
        root.addSubview(&bottom);
        let sidebar = Sidebar::new(root, &bar);
        let slider =
            NSSlider::initWithFrame(NSSlider::alloc(mtm), rect(226., 11., width - 244., 24.));
        slider.setMinValue(1.);
        slider.setMaxValue(count.max(2) as f64);
        slider.setEnabled(count > 1);
        slider.setToolTip(Some(ns_string!("Go to page")));
        slider.setAutoresizingMask(Mask::ViewWidthSizable);
        bottom.addSubview(&slider);
        let badge = NSTextField::labelWithString(ns_string!(""), mtm);
        badge.setAlignment(NSTextAlignment::Center);
        badge.setDrawsBackground(true);
        badge.setBackgroundColor(Some(&NSColor::windowBackgroundColor()));
        root.addSubview(&badge);
        let button = |symbol: &str, label: &str, x: f64| {
            let label = NSString::from_str(label);
            let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
                &NSString::from_str(symbol),
                Some(&label),
            )
            .expect("macOS 14 symbol");
            // SAFETY: Targets are installed after the controller is initialized.
            let button =
                unsafe { NSButton::buttonWithImage_target_action(&image, None, None, mtm) };
            button.setFrame(rect(x, 8., 34., 30.));
            button.setToolTip(Some(&label));
            button.setRefusesFirstResponder(true);
            bar.addSubview(&button);
            button
        };
        let home = button("chevron.backward", "Back to Library", 6.);
        home.setImagePosition(objc2_app_kit::NSCellImagePosition::ImageLeft);
        home.setImageHugsTitle(true);
        home.setKeyEquivalent(ns_string!("\u{1b}"));
        home.setKeyEquivalentModifierMask(objc2_app_kit::NSEventModifierFlags::empty());
        home.setToolTip(Some(ns_string!("Back to Library (Esc)")));
        let add = button("plus", "Add to Library", 0.);
        add.setImageHugsTitle(true);
        add.setHidden(true);
        let previous = button("chevron.left", "Previous page", 10.);
        let next = button("chevron.right", "Next page", 44.);
        bottom.addSubview(&previous);
        bottom.addSubview(&next);
        let page = NSTextField::textFieldWithString(ns_string!("1"), mtm);
        page.setFrame(rect(90., 11., 57., 24.));
        page.setAlignment(NSTextAlignment::Center);
        page.setToolTip(Some(ns_string!("Go to page (⌘L)")));
        bottom.addSubview(&page);

        let label = |x: f64, width: f64, text: &str| {
            let field = NSTextField::labelWithString(&NSString::from_str(text), mtm);
            field.setFrame(rect(x, 13., width, 19.));
            field.setTextColor(Some(&NSColor::secondaryLabelColor()));
            bar.addSubview(&field);
            field
        };
        let count = label(153., 72., &format!("of {count}"));
        bottom.addSubview(&count);
        let search = NSSearchField::initWithFrame(
            NSSearchField::alloc(mtm),
            rect(176., 10., width - 476., 26.),
        );
        search.setPlaceholderString(Some(ns_string!("Find in Document")));
        search.setToolTip(Some(ns_string!("Press Return to search (⌘F)")));
        search.setSendsWholeSearchString(true);
        search.setAutoresizingMask(Mask::ViewWidthSizable);
        bar.addSubview(&search);

        let status = label(width - 300., 80., "");
        status.setAlignment(NSTextAlignment::Center);
        let back = button("chevron.up", "Previous match", width - 218.);
        let forward = button("chevron.down", "Next match", width - 184.);
        status.setAutoresizingMask(Mask::ViewMinXMargin);
        back.setAutoresizingMask(Mask::ViewMinXMargin);
        forward.setAutoresizingMask(Mask::ViewMinXMargin);
        Self {
            home,
            add,
            sidebar,
            slider,
            badge,
            count,
            page,
            previous,
            next,
            search,
            status,
            back,
            forward,
        }
    }

    pub fn apply_fonts(&self, fonts: &Fonts) {
        self.home.setFont(Some(&fonts.get(Weight::SemiBold, 12)));
        self.add.setFont(Some(&fonts.get(Weight::SemiBold, 12)));
        self.page.setFont(Some(&fonts.get(Weight::Regular, 13)));
        self.search.setFont(Some(&fonts.get(Weight::Regular, 13)));
        self.badge.setFont(Some(&fonts.get(Weight::Regular, 11)));
        self.count.setFont(Some(&fonts.get(Weight::Regular, 12)));
        self.status.setFont(Some(&fonts.get(Weight::Regular, 12)));
        self.sidebar.apply_fonts(fonts);
    }

    pub fn set_direction(&self, rtl: bool) {
        for (button, left, label) in [
            (&self.previous, !rtl, "Previous page"),
            (&self.next, rtl, "Next page"),
        ] {
            button.setFrame(rect(if left { 10. } else { 44. }, 8., 34., 30.));
            let symbol = if left {
                "chevron.left"
            } else {
                "chevron.right"
            };
            let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
                &NSString::from_str(symbol),
                Some(&NSString::from_str(label)),
            );
            button.setImage(image.as_deref());
        }
    }

    pub fn show_add(&self, visible: bool) {
        self.add.setHidden(!visible);
        if let Some(window) = self.home.window() {
            self.resize_header(window.contentView().unwrap().bounds().size.width);
        }
    }

    pub fn resize_header(&self, width: f64) {
        let add_space = if self.add.isHidden() {
            0.
        } else if width >= 740. {
            150.
        } else {
            38.
        };
        let expanded = width >= 740. + add_space;
        self.home.setTitle(if expanded {
            ns_string!("Back to Library (Esc)")
        } else {
            ns_string!("Esc")
        });
        let extra = if expanded { 152. } else { 34. };
        self.home.setFrame(rect(6., 8., 34. + extra, 30.));
        if add_space > 0. {
            use objc2_app_kit::NSCellImagePosition;
            self.add.setTitle(ns_string!("Add to Library"));
            self.add.setImagePosition(if width >= 740. {
                NSCellImagePosition::ImageLeft
            } else {
                NSCellImagePosition::ImageOnly
            });
            self.add
                .setFrame(rect(44. + extra, 8., add_space - 4., 30.));
        }
        let offset = extra + add_space;
        self.sidebar
            .mode
            .setFrame(rect(44. + offset, 9., 126., 28.));
        let compact = add_space > 0. && width - 476. - offset < 50.;
        self.status.setHidden(compact);
        let search_width = width - 476. - offset + if compact { 80. } else { 0. };
        self.search
            .setFrame(rect(176. + offset, 10., search_width, 26.));
    }

    pub fn bind(&self, reader: &Reader) {
        let bind = |control: &NSControl, action: Sel| {
            // SAFETY: Each action accepts one sender. The window retains the reader
            // through the application delegate while these controls are active.
            unsafe {
                control.setTarget(Some(reader));
                control.setAction(Some(action));
            }
        };
        // The application delegate handles this action via the responder chain.
        unsafe {
            self.home.setAction(Some(sel!(returnToLibrary:)));
        }
        bind(&self.add, sel!(addCurrentDocument:));
        self.sidebar.bind(reader);
        bind(&self.slider, sel!(scrub:));
        bind(&self.page, sel!(submitPage:));
        bind(&self.previous, sel!(previousPage:));
        bind(&self.next, sel!(nextPage:));
        bind(&self.search, sel!(submitSearch:));
        bind(&self.back, sel!(previousMatch:));
        bind(&self.forward, sel!(nextMatch:));
    }
}
