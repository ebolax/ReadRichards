//! Application appearance and language are independent of Reader layout preferences.
use crate::{
    Delegate,
    fonts::{Fonts, Typeface, Weight},
    i18n::{Language, ns},
    window::rect,
};
use objc2::{DefinedClass, MainThreadOnly, rc::Retained, sel};
use objc2_app_kit::*;
use objc2_foundation::{NSString, ns_string};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

const OPTIONS: [(Theme, &str, &str); 3] = [
    (Theme::System, "settings.system", "display"),
    (Theme::Light, "settings.light", "sun.max"),
    (Theme::Dark, "settings.dark", "moon"),
];

impl Theme {
    pub(super) fn apply(self, app: &NSApplication) {
        // SAFETY: Both appearance names are AppKit constants available since macOS 10.14.
        let appearance = match self {
            Self::System => None,
            Self::Light => NSAppearance::appearanceNamed(unsafe { NSAppearanceNameAqua }),
            Self::Dark => NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua }),
        };
        app.setAppearance(appearance.as_deref());
    }
}

pub(super) struct SettingsWindow {
    pub panel: Retained<NSPanel>,
    title: Retained<NSTextField>,
    pub theme: Retained<NSSegmentedControl>,
    hint: Retained<NSTextField>,
    font_title: Retained<NSTextField>,
    pub font: Retained<NSPopUpButton>,
    language_title: Retained<NSTextField>,
    pub language: Retained<NSPopUpButton>,
}

impl SettingsWindow {
    fn localize(&self) {
        self.panel.setTitle(&ns("settings.title"));
        self.title.setStringValue(&ns("settings.appearance"));
        self.hint.setStringValue(&ns("settings.hint"));
        self.font_title.setStringValue(&ns("settings.font"));
        self.language_title.setStringValue(&ns("settings.language"));
        for (theme, key, _) in OPTIONS {
            self.theme.setLabel_forSegment(&ns(key), theme as isize);
        }
        self.font
            .itemAtIndex(Typeface::System.index())
            .unwrap()
            .setTitle(&ns("settings.system"));
        self.font.synchronizeTitleAndSelectedItem();
        for (i, (_, key)) in Language::OPTIONS.iter().enumerate() {
            self.language
                .itemAtIndex(i as isize)
                .unwrap()
                .setTitle(&ns(key));
        }
        self.language.synchronizeTitleAndSelectedItem();
    }

    fn apply_fonts(&self, fonts: &Fonts) {
        for title in [&self.title, &self.font_title, &self.language_title] {
            title.setFont(Some(&fonts.get(Weight::ExtraBold, 15)));
        }
        let button = fonts.get(Weight::SemiBold, 13);
        self.theme.setFont(Some(&button));
        self.font.setFont(Some(&button));
        self.language.setFont(Some(&button));
        self.hint.setFont(Some(&fonts.get(Weight::Regular, 12)));
    }
}

pub(super) fn create(delegate: &Delegate) -> SettingsWindow {
    let mtm = delegate.mtm();
    let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
        NSPanel::alloc(mtm),
        rect(0., 0., 394., 322.),
        NSWindowStyleMask::Titled | NSWindowStyleMask::Closable,
        NSBackingStoreType::Buffered,
        false,
    );
    // SAFETY: The delegate owns the panel and reuses it after closing.
    unsafe { panel.setReleasedWhenClosed(false) };

    panel.setHidesOnDeactivate(false);
    panel.center();
    let root = panel.contentView().unwrap();
    let title = NSTextField::labelWithString(ns_string!(""), mtm);
    title.setFrame(rect(23., 279., 348., 23.));
    root.addSubview(&title);

    let choice = NSSegmentedControl::initWithFrame(
        NSSegmentedControl::alloc(mtm),
        rect(19., 233., 356., 36.),
    );
    choice.setControlSize(NSControlSize::Large);
    choice.setSegmentCount(OPTIONS.len() as isize);
    for (theme, _, symbol) in OPTIONS {
        let icon = NSImage::imageWithSystemSymbolName_accessibilityDescription(
            &NSString::from_str(symbol),
            None,
        );
        choice.setImage_forSegment(icon.as_deref(), theme as isize);
        choice.setWidth_forSegment(112., theme as isize);
    }
    choice.setSelectedSegment(delegate.ivars().storage.theme().unwrap_or_default() as isize);
    // SAFETY: The delegate outlives the panel and accepts this control as sender.
    unsafe {
        choice.setTarget(Some(delegate));
        choice.setAction(Some(sel!(changeTheme:)));
    }
    root.addSubview(&choice);
    let hint = NSTextField::labelWithString(ns_string!(""), mtm);
    hint.setTextColor(Some(&NSColor::secondaryLabelColor()));
    hint.setFrame(rect(23., 205., 348., 19.));
    root.addSubview(&hint);
    let font_title = NSTextField::labelWithString(ns_string!(""), mtm);
    font_title.setFrame(rect(23., 158., 348., 23.));
    root.addSubview(&font_title);
    let font = NSPopUpButton::initWithFrame_pullsDown(
        NSPopUpButton::alloc(mtm),
        rect(23., 111., 348., 36.),
        false,
    );
    font.setControlSize(NSControlSize::Large);
    for (_, name) in Typeface::OPTIONS {
        font.addItemWithTitle(&NSString::from_str(name));
    }
    font.selectItemAtIndex(delegate.ivars().fonts.face().index());
    // SAFETY: The delegate owns the panel and accepts the pop-up button.
    unsafe {
        font.setTarget(Some(delegate));
        font.setAction(Some(sel!(changeInterfaceFont:)));
    }
    root.addSubview(&font);
    let language_title = NSTextField::labelWithString(ns_string!(""), mtm);
    language_title.setFrame(rect(23., 70., 348., 23.));
    root.addSubview(&language_title);
    let language = NSPopUpButton::initWithFrame_pullsDown(
        NSPopUpButton::alloc(mtm),
        rect(23., 23., 348., 36.),
        false,
    );
    language.setControlSize(NSControlSize::Large);
    let saved = delegate.ivars().storage.language().unwrap_or_default();
    for (option, key) in Language::OPTIONS {
        language.addItemWithTitle(&ns(key));
        if option == saved {
            language.selectItemAtIndex(option as isize);
        }
    }
    // SAFETY: The delegate owns this panel and accepts the pop-up button.
    unsafe {
        language.setTarget(Some(delegate));
        language.setAction(Some(sel!(changeLanguage:)));
    }
    root.addSubview(&language);
    let settings = SettingsWindow {
        language_title,
        language,
        panel,
        title,
        theme: choice,
        hint,
        font_title,
        font,
    };
    settings.localize();
    settings.apply_fonts(&delegate.ivars().fonts);
    settings
}

pub(super) fn change_font(delegate: &Delegate, choice: &NSPopUpButton) {
    let Some(&(face, _)) = Typeface::OPTIONS.get(choice.indexOfSelectedItem() as usize) else {
        return;
    };
    let state = delegate.ivars();
    if let Err(error) = state.storage.save_typeface(face) {
        choice.selectItemAtIndex(state.fonts.face().index());
        show_error(delegate, error);
        return;
    }
    state.fonts.select(face);
    if let Some(settings) = state.settings.get() {
        settings.apply_fonts(&state.fonts);
    }
    if let Some(reader) = state.reader.borrow().as_ref() {
        reader.apply_fonts(&state.fonts);
    } else {
        delegate.refresh_library();
    }
}

pub(super) fn change_theme(delegate: &Delegate, choice: &NSSegmentedControl) {
    let Some(&(theme, _, _)) = OPTIONS.get(choice.selectedSegment() as usize) else {
        return;
    };
    let storage = &delegate.ivars().storage;
    if let Err(error) = storage.save_theme(theme) {
        choice.setSelectedSegment(storage.theme().unwrap_or_default() as isize);
        show_error(delegate, error);
        return;
    }
    theme.apply(&NSApplication::sharedApplication(delegate.mtm()));
}

pub(super) fn change_language(delegate: &Delegate, choice: &NSPopUpButton) {
    let Some(&(language, _)) = Language::OPTIONS.get(choice.indexOfSelectedItem() as usize) else {
        return;
    };
    let state = delegate.ivars();
    if let Err(error) = state.storage.save_language(language) {
        choice.selectItemAtIndex(state.storage.language().unwrap_or_default() as isize);
        show_error(delegate, error);
        return;
    }
    language.apply();
    if let Some(settings) = state.settings.get() {
        settings.localize();
    }
    let reader = state.reader.borrow().clone();
    crate::menu::install(
        &NSApplication::sharedApplication(delegate.mtm()),
        delegate,
        reader.as_deref(),
    );
    if let Some(reader) = reader {
        reader.localize(state.window.get().unwrap());
    } else {
        delegate.refresh_library();
    }
}

fn show_error(delegate: &Delegate, error: anyhow::Error) {
    let alert = NSAlert::new(delegate.mtm());
    alert.setMessageText(&ns("settings.error"));
    alert.setInformativeText(&NSString::from_str(&error.to_string()));
    alert.runModal();
}
