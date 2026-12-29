use super::{Reader, layout::*};
use crate::i18n::{ns, t, text};
use crate::{
    fonts::{Fonts, Weight},
    window::rect,
};
use objc2::{MainThreadOnly, rc::Retained, sel};
use objc2_app_kit::{
    NSAutoresizingMaskOptions as Mask, NSButton, NSColor, NSControl, NSPopUpButton, NSScrollView,
    NSSegmentedControl, NSSlider, NSTextField, NSView,
};
use objc2_foundation::{NSPoint, NSString};

pub const WIDTH: f64 = 300.;
const HEIGHT: f64 = 602.;
const MODES: [Mode; 4] = [
    Mode::Single,
    Mode::Spreads,
    Mode::Horizontal,
    Mode::Continuous,
];
const TITLES: [&str; MODES.len()] = [
    "reader.single",
    "reader.spreads",
    "reader.horizontal",
    "reader.continuous",
];
const DIRECTIONS: [Direction; 3] = [Direction::Auto, Direction::Ltr, Direction::Rtl];
const FITS: [Fit; 4] = [Fit::Smart, Fit::Page, Fit::Width, Fit::Height];
const WIDE: [Wide; 3] = [Wide::Keep, Wide::Split, Wide::Rotate];

pub struct Sidebar {
    labels: Vec<(Retained<NSTextField>, u8, &'static str)>,
    container: Retained<NSView>,
    pub scroll: Retained<NSScrollView>,
    toggle: Retained<NSButton>,
    close: Retained<NSButton>,
    pub(super) mode: Retained<NSPopUpButton>,
    modes: Vec<Retained<NSButton>>,
    spacing: Retained<NSButton>,
    gap: Retained<NSSlider>,
    gap_label: Retained<NSTextField>,
    direction: Retained<NSSegmentedControl>,
    fit: Retained<NSSegmentedControl>,
    zoom: Retained<NSSlider>,
    zoom_label: Retained<NSTextField>,
    presets: Vec<Retained<NSButton>>,
    trim: Retained<NSButton>,
    numbers: Retained<NSButton>,
    wide: Retained<NSSegmentedControl>,
    awake: Retained<NSButton>,
}

impl Sidebar {
    pub fn new(root: &NSView, bar: &NSView) -> Self {
        let mtm = root.mtm();
        let size = root.bounds().size;
        let mode = NSPopUpButton::initWithFrame_pullsDown(
            NSPopUpButton::alloc(mtm),
            rect(44., 9., 126., 28.),
            false,
        );

        bar.addSubview(&mode);
        let scroll = NSScrollView::initWithFrame(
            NSScrollView::alloc(mtm),
            rect(
                size.width - WIDTH,
                super::controls::HEIGHT,
                WIDTH,
                size.height - 2. * super::controls::HEIGHT,
            ),
        );
        scroll.setHasVerticalScroller(true);
        scroll.setAutoresizingMask(Mask::ViewMinXMargin | Mask::ViewHeightSizable);
        let body = NSView::initWithFrame(NSView::alloc(mtm), rect(0., 0., 280., HEIGHT));
        let container = NSView::initWithFrame(NSView::alloc(mtm), body.bounds());
        body.setAutoresizingMask(Mask::ViewMinYMargin);
        container.addSubview(&body);
        scroll.setDocumentView(Some(&container));
        scroll.setHidden(true);
        root.addSubview(&scroll);
        let mut labels = Vec::new();
        let mut label = |key: &'static str, x: f64, y: f64, w: f64, font: u8| {
            let field = NSTextField::labelWithString(&NSString::from_str(""), mtm);
            field.setFrame(rect(x, HEIGHT - y - 24., w, 23.));
            labels.push((field.clone(), font, key));
            if font <= 11 {
                field.setTextColor(Some(&NSColor::secondaryLabelColor()));
            }
            body.addSubview(&field);
            field
        };
        let button = |title: &str, x: f64, y: f64, w: f64| {
            // SAFETY: The controller binds all actions after initialization.
            let b = unsafe {
                NSButton::buttonWithTitle_target_action(&NSString::from_str(title), None, None, mtm)
            };
            b.setFrame(rect(x, HEIGHT - y - 32., w, 32.));
            b.setRefusesFirstResponder(true);
            body.addSubview(&b);
            b
        };
        let toggle = unsafe {
            NSButton::buttonWithTitle_target_action(&NSString::from_str(""), None, None, mtm)
        };
        toggle.setRefusesFirstResponder(true);
        toggle.setFrame(rect(size.width - 148., 7., 140., 32.));
        toggle.setAutoresizingMask(Mask::ViewMinXMargin);
        bar.addSubview(&toggle);
        label("reader.settings", 16., 15., 215., 18);
        let close = button("×", 239., 9., 34.);

        label("reader.layout", 16., 54., 250., 11);
        label("reader.mode", 16., 76., 248., 13);
        let modes = (0..MODES.len())
            .map(|i| {
                let b = button(
                    "",
                    12. + (i % 2) as f64 * 132.,
                    99. + (i / 2) as f64 * 32.,
                    130.,
                );
                b.setButtonType(objc2_app_kit::NSButtonType::PushOnPushOff);
                b.setTag(10 + i as isize);
                b
            })
            .collect();
        let check = |y: f64| {
            let b = unsafe {
                NSButton::checkboxWithTitle_target_action(&NSString::from_str(""), None, None, mtm)
            };
            b.setFrame(rect(16., HEIGHT - y - 22., 250., 22.));
            body.addSubview(&b);
            b
        };
        let slider = |x: f64, y: f64, w: f64, min: f64, max: f64| {
            let control =
                NSSlider::initWithFrame(NSSlider::alloc(mtm), rect(x, HEIGHT - y - 24., w, 24.));
            control.setContinuous(false);
            control.setMinValue(min);
            control.setMaxValue(max);

            body.addSubview(&control);
            control
        };
        let segments = |y: f64| {
            let control = NSSegmentedControl::initWithFrame(
                NSSegmentedControl::alloc(mtm),
                rect(12., HEIGHT - y - 51., 262., 29.),
            );
            body.addSubview(&control);
            control
        };
        let spacing = check(169.);
        let gap = slider(16., 195., 184., 0., 64.);
        let gap_label = label("", 211., 198., 65., 11);
        label("reader.direction", 16., 226., 248., 13);
        let direction = segments(226.);
        label("reader.pageHeading", 16., 298., 248., 11);
        label("reader.fit", 16., 320., 248., 13);
        let fit = segments(320.);
        let zoom = slider(48., 380., 118., 25., 500.);
        let zoom_label = label("", 205., 383., 55., 11);
        let presets = [
            ("−", 12., 376., 36., 21),
            ("+", 165., 376., 36., 22),
            ("↺", 242., 376., 34., 23),
            ("", 12., 409., 66., 100),
            ("", 78., 409., 66., 150),
            ("", 144., 409., 66., 200),
            ("", 210., 409., 66., 300),
        ]
        .into_iter()
        .map(|(name, x, y, w, tag)| {
            let b = button(name, x, y, w);
            b.setTag(tag);
            b
        })
        .collect();
        let trim = check(451.);
        let numbers = check(480.);
        label("reader.wide", 16., 509., 248., 13);
        let wide = segments(509.);
        let awake = check(568.);
        Self {
            labels,
            container,
            scroll,
            toggle,
            close,
            mode,
            modes,
            spacing,
            gap,
            gap_label,
            direction,
            fit,
            zoom,
            zoom_label,
            presets,
            trim,
            numbers,
            wide,
            awake,
        }
    }
    pub fn localize(&self) {
        for (label, _, key) in &self.labels {
            if !key.is_empty() {
                label.setStringValue(&ns(key));
            }
        }
        self.mode.removeAllItems();
        for (button, key) in self.modes.iter().zip(TITLES) {
            self.mode.addItemWithTitle(&ns(key));
            button.setTitle(&ns(key));
        }
        for (button, key) in [
            (&self.toggle, "reader.settings"),
            (&self.spacing, "reader.gap"),
            (&self.trim, "reader.trim"),
            (&self.numbers, "reader.number"),
            (&self.awake, "reader.awake"),
        ] {
            button.setTitle(&ns(key));
        }
        for button in &self.presets {
            if button.tag() >= 100 {
                button.setTitle(&NSString::from_str(&text(
                    "reader.percent",
                    &[("value", button.tag().to_string())],
                )));
            }
        }
        self.close.setToolTip(Some(&ns("reader.close")));
        self.gap.setToolTip(Some(&ns("reader.gapSize")));
        self.zoom.setToolTip(Some(&ns("reader.zoom")));
        for (control, title, keys) in [
            (
                &self.direction,
                "reader.direction",
                &["reader.autoLtr", "reader.ltr", "reader.rtl"][..],
            ),
            (
                &self.fit,
                "reader.fit",
                &[
                    "reader.smart",
                    "reader.page",
                    "reader.width",
                    "reader.height",
                ][..],
            ),
            (
                &self.wide,
                "reader.wide",
                &["reader.keep", "reader.split", "reader.rotate"][..],
            ),
        ] {
            control.setToolTip(Some(&ns(title)));
            control.setSegmentCount(keys.len() as isize);
            for (i, key) in keys.iter().enumerate() {
                control.setLabel_forSegment(&ns(key), i as isize);
                control.setWidth_forSegment(248. / keys.len() as f64, i as isize);
            }
        }
    }

    pub fn apply_fonts(&self, fonts: &Fonts) {
        for (field, size, _) in &self.labels {
            let weight = if *size == 18 {
                Weight::ExtraBold
            } else {
                Weight::Medium
            };
            field.setFont(Some(&fonts.get(weight, *size)));
        }
        self.mode.setFont(Some(&fonts.get(Weight::Medium, 12)));
        for button in [&self.spacing, &self.trim, &self.numbers, &self.awake] {
            button.setFont(Some(&fonts.get(Weight::Medium, 13)));
        }
        for button in self
            .modes
            .iter()
            .chain(&self.presets)
            .chain([&self.toggle, &self.close])
        {
            button.setFont(Some(&fonts.get(Weight::SemiBold, 12)));
        }
        for segment in [&self.direction, &self.fit, &self.wide] {
            segment.setFont(Some(&fonts.get(Weight::SemiBold, 11)));
        }
    }

    pub fn bind(&self, reader: &Reader) {
        let bind = |c: &NSControl, action| unsafe {
            c.setTarget(Some(reader));
            c.setAction(Some(action));
        };
        for c in [&self.toggle, &self.close] {
            bind(c, sel!(toggleSettings:));
        }
        let controls: [&NSControl; 10] = [
            &self.mode,
            &self.spacing,
            &self.gap,
            &self.direction,
            &self.fit,
            &self.zoom,
            &self.trim,
            &self.numbers,
            &self.wide,
            &self.awake,
        ];
        for c in controls {
            bind(c, sel!(changeSettings:));
        }
        for b in self.modes.iter().chain(&self.presets) {
            bind(b, sel!(changeSettings:));
        }
    }
    pub fn resize(&self) {
        let height = self.scroll.contentSize().height.max(HEIGHT);
        self.container
            .setFrameSize(objc2_foundation::NSSize::new(280., height));
    }
    pub fn toggle(&self) {
        let show = self.scroll.isHidden();
        self.scroll.setHidden(!show);
        if show {
            self.scroll.contentView().scrollToPoint(NSPoint::new(
                0.,
                (HEIGHT - self.scroll.contentSize().height).max(0.),
            ));
        }
    }
    pub fn read(&self, sender: &NSControl) -> Preferences {
        let tag = sender.tag();
        let mode = if (10..10 + MODES.len() as isize).contains(&tag) {
            MODES[tag as usize - 10]
        } else {
            MODES[self.mode.indexOfSelectedItem() as usize]
        };
        let zoom = self.zoom.doubleValue();
        let zoom = match tag {
            21 => zoom / 1.15,
            22 => zoom * 1.15,
            23 => 100.,
            100 | 150 | 200 | 300 => tag as f64,
            _ => zoom,
        };
        Preferences {
            mode,
            zoom: zoom.round().clamp(25., 500.) as u16,
            gap: self.gap.doubleValue().round() as u8,
            direction: DIRECTIONS[self.direction.selectedSegment() as usize],
            fit: FITS[self.fit.selectedSegment() as usize],
            wide: WIDE[self.wide.selectedSegment() as usize],
            spacing: self.spacing.state() == 1,
            trim: self.trim.state() == 1,
            numbers: self.numbers.state() == 1,
            awake: self.awake.state() == 1,
        }
    }
    pub(super) fn sync_zoom(&self, zoom: u16) {
        self.zoom.setDoubleValue(zoom.into());
        self.zoom_label.setStringValue(&NSString::from_str(&text(
            "reader.percent",
            &[("value", zoom.to_string())],
        )));
    }

    pub fn sync(&self, p: Preferences, rtl: bool) {
        self.mode.selectItemAtIndex(p.mode as isize);
        for (i, b) in self.modes.iter().enumerate() {
            b.setState((i == p.mode as usize).into());
        }
        self.direction.setLabel_forSegment(
            &ns(if rtl {
                "reader.autoRtl"
            } else {
                "reader.autoLtr"
            }),
            0,
        );
        self.direction.setSelectedSegment(p.direction as isize);
        self.fit.setSelectedSegment(p.fit as isize);
        self.wide.setSelectedSegment(p.wide as isize);
        for (b, value) in [
            (&self.spacing, p.spacing),
            (&self.trim, p.trim),
            (&self.numbers, p.numbers),
            (&self.awake, p.awake),
        ] {
            b.setState(value.into());
        }
        self.sync_zoom(p.zoom);
        self.gap.setEnabled(p.spacing);
        self.gap.setDoubleValue(p.gap.into());
        self.gap_label
            .setStringValue(&NSString::from_str(&if p.spacing {
                text("reader.points", &[("value", p.gap.to_string())])
            } else {
                t("reader.off").into()
            }));
    }
}

#[cfg(test)]
impl Sidebar {
    pub(super) fn check_inputs(&self, reader: &Reader) {
        use objc2::DefinedClass;
        let s = reader.ivars();
        assert_eq!(self.mode.numberOfItems(), 4);
        assert_eq!(self.toggle.title().to_string(), "Reader Settings");
        unsafe {
            self.modes[0].performClick(None);
            assert_eq!(s.prefs.get().mode, Mode::Single);
            self.presets[4].performClick(None);
            assert_eq!(s.prefs.get().zoom, 150);
            self.presets[2].performClick(None);
            assert_eq!(s.prefs.get().zoom, 100);
            self.awake.performClick(None);
            assert!(s.activity.borrow().is_some());
            self.awake.performClick(None);
            assert!(s.activity.borrow().is_none());
            self.modes[2].performClick(None);
            assert_eq!(s.prefs.get().mode, Mode::Horizontal);
            assert_eq!(
                self.mode.titleOfSelectedItem().unwrap(),
                ns("reader.horizontal")
            );
            self.modes[3].performClick(None);
        }
        assert_eq!(
            s.storage.get().unwrap().reader_preferences().unwrap(),
            Preferences::default()
        );
    }
}
