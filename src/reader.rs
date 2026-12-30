use crate::i18n::{ns, pages, t};
use crate::storage::{Progress, Storage};
use crate::window::rect;
use objc2::runtime::ProtocolObject;
use objc2::{
    DefinedClass, MainThreadOnly, define_class, msg_send, rc::Retained, runtime::AnyObject,
};
use objc2_app_kit::{NSBeep, NSControl, NSView, NSWindow};
use objc2_foundation::{NSActivityOptions, NSProcessInfo};
use objc2_foundation::{NSObject, NSObjectProtocol, NSString, NSURL, ns_string};
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;

mod document;
pub(crate) mod layout;
mod paged;
mod sidebar;
use layout::{Direction, Layout, Mode, Preferences, Wide};
mod mouse;
mod pdf;
use document::{DocumentReader, ReaderCapabilities};
pub(crate) use document::{cover, page_count, source};
mod controls;
#[cfg(test)]
mod smoke;
use controls::Controls;

pub(super) struct State {
    document: Box<dyn DocumentReader>,
    controls: Controls,
    path: Option<std::path::PathBuf>,
    progress: OnceCell<Progress>,
    storage: OnceCell<Rc<Storage>>,
    prefs: Cell<Preferences>,
    step: Cell<usize>,
    mouse: mouse::MouseState,
    spreads: RefCell<Vec<usize>>,
    rendering: Cell<bool>,
    activity: RefCell<Option<Retained<ProtocolObject<dyn NSObjectProtocol>>>>,
    query: RefCell<String>,
    index: Cell<Option<usize>>,
}
define_class!(
    // SAFETY: AppKit owns the main run loop. The app retains one controller per open document.
    #[unsafe(super = NSObject)]
    #[name = "ReadRichardsReader"]
    #[thread_kind = MainThreadOnly]
    #[ivars = State]
    pub(super) struct Reader;

    unsafe impl NSObjectProtocol for Reader {}

    impl Reader {
        #[unsafe(method(addCurrentDocument:))]
        fn add_current_document(&self, _: &AnyObject) {
            let s = self.ivars();
            let (Some(storage), Some(path)) = (s.storage.get(), s.path.as_deref()) else { return };
            if s.progress.get().is_some() { return; }
            match storage.open_document_at(path, s.document.page_count(), Some(self.page())) {
                Ok(progress) => {
                    let _ = s.progress.set(progress);
                    s.controls.show_add(false);
                }
                Err(error) => {
                    let alert = objc2_app_kit::NSAlert::new(self.mtm());
                    alert.setMessageText(&ns("reader.addError"));
                    alert.setInformativeText(&NSString::from_str(&format!("{error:#}")));
                    alert.runModal();
                }
            }
        }

        #[unsafe(method(previousPage:))]
        fn previous_page(&self, _: &AnyObject) { self.turn(false); }

        #[unsafe(method(nextPage:))]
        fn next_page(&self, _: &AnyObject) { self.turn(true); }

        #[unsafe(method(toggleSettings:))]
        fn toggle_settings(&self, _: &AnyObject) {
            self.ivars().controls.sidebar.toggle();
            self.resize();
        }

        #[unsafe(method(changeSettings:))]
        fn change_settings(&self, sender: &NSControl) {
            let s = self.ivars();
            let prefs = s.controls.sidebar.read(sender);
            self.configure(prefs);
            self.save_preferences();
        }

        #[unsafe(method(saveWheelZoom:))]
        fn save_wheel_zoom(&self, _: Option<&AnyObject>) {
            self.flush_zoom();
        }

        #[unsafe(method(scrub:))]
        fn scrub(&self, _: &AnyObject) {
            let value = self.ivars().controls.slider.doubleValue().round() as usize;
            self.go(self.slider_position(value));
        }

        #[unsafe(method(firstPage:))]
        fn first_page(&self, _: &AnyObject) { self.go(1); }

        #[unsafe(method(lastPage:))]
        fn last_page(&self, _: &AnyObject) { self.go(self.ivars().document.page_count()); }

        #[unsafe(method(focusPage:))]
        fn focus_page(&self, _: &AnyObject) {
            // SAFETY: The text field is installed in the active window.
            unsafe { self.ivars().controls.page.selectText(None) };
        }

        #[unsafe(method(submitPage:))]
        fn submit_page(&self, _: &AnyObject) {
            let field = &self.ivars().controls.page;
            let value = field.stringValue().to_string();
            match value.trim().parse::<usize>() {
                Ok(number) if (1..=self.ivars().document.page_count()).contains(&number) => self.go(number),
                _ => {
                    NSBeep();
                    self.update_page();
                    unsafe { field.selectText(None) };
                }
            }
        }

        #[unsafe(method(focusSearch:))]
        fn focus_search(&self, _: &AnyObject) {
            if self.capabilities().search { unsafe { self.ivars().controls.search.selectText(None) }; }
        }

        #[unsafe(method(submitSearch:))]
        fn submit_search(&self, _: &AnyObject) { self.find(false); }

        #[unsafe(method(nextMatch:))]
        fn next_match(&self, _: &AnyObject) { self.find(false); }

        #[unsafe(method(previousMatch:))]
        fn previous_match(&self, _: &AnyObject) { self.find(true); }

        #[unsafe(method(clearSearch:))]
        fn clear_search(&self, _: &AnyObject) {
            self.ivars().controls.search.setStringValue(ns_string!(""));
            self.find(false);
            self.focus_document();
        }

        #[unsafe(method(selectPageText:))]
        fn select_page_text(&self, _: &AnyObject) {
            let s = self.ivars();
            self.focus_document();

            if !self.capabilities().selection || !s.document.select_page_text() { NSBeep(); }
        }

        #[unsafe(method(findSelection:))]
        fn find_selection(&self, _: &AnyObject) {
            let s = self.ivars();
            let caps = self.capabilities();
            if caps.search && caps.selection && let Some(text) = s.document.selected_text() {
                s.controls.search.setStringValue(&NSString::from_str(&text));
                self.find(false);
            } else { NSBeep(); }
        }
    }
);

impl Reader {
    pub(super) fn localize(&self, window: &NSWindow) {
        let s = self.ivars();
        let count = s.document.page_count();
        window.setSubtitle(&NSString::from_str(&pages(count)));
        s.controls.localize(count);
        s.controls
            .resize_header(window.contentView().unwrap().bounds().size.width);
        s.controls.set_direction(self.rtl());
        s.controls.sidebar.sync(s.prefs.get(), s.document.rtl());
        self.update_results();
    }

    pub(super) fn apply_fonts(&self, fonts: &crate::fonts::Fonts) {
        self.ivars().controls.apply_fonts(fonts);
    }

    pub(super) fn capabilities(&self) -> ReaderCapabilities {
        self.ivars().document.capabilities()
    }

    pub(super) fn open(window: &NSWindow, url: &NSURL) -> Result<Retained<Self>, &'static str> {
        let mut area = window.contentView().unwrap().bounds();
        area.origin.y = controls::HEIGHT;
        area.size.height -= 2. * controls::HEIGHT;
        let document = document::open(window, url, area)?;
        Ok(Self::install(window, url, document))
    }

    fn install(
        window: &NSWindow,
        url: &NSURL,
        document: Box<dyn DocumentReader>,
    ) -> Retained<Self> {
        let mtm = window.mtm();
        let count = document.page_count();
        let frame = window.contentView().unwrap().bounds();
        let root = NSView::initWithFrame(NSView::alloc(mtm), frame);
        root.addSubview(document.view());
        let controls = Controls::new(&root, count);

        controls.search.setEnabled(document.capabilities().search);
        let this = Self::alloc(mtm).set_ivars(State {
            document,
            controls,
            path: url.to_file_path(),
            progress: OnceCell::new(),
            storage: OnceCell::new(),
            prefs: Cell::default(),
            step: Cell::default(),
            mouse: mouse::MouseState::default(),
            spreads: RefCell::new(vec![1]),
            rendering: Cell::default(),
            activity: RefCell::default(),
            query: RefCell::default(),
            index: Cell::new(None),
        });
        // SAFETY: NSObject's designated initializer takes no arguments.
        let reader: Retained<Self> = unsafe { msg_send![super(this), init] };
        let s = reader.ivars();
        s.controls.bind(&reader);
        s.controls.resize_header(frame.size.width);
        window.setContentView(Some(&root));

        s.document.attach(&reader);
        window.setRepresentedURL(Some(url));
        if let Some(name) = url.lastPathComponent() {
            window.setTitle(&name);
        }
        window.setSubtitle(&NSString::from_str(&pages(count)));
        reader.configure(Preferences::default());
        reader.update_results();
        reader.focus_document();

        reader
    }

    // Register only after validation and detaching the previous reader.
    pub(super) fn track(
        &self,
        storage: &Rc<Storage>,
        policy: crate::LibraryPolicy,
    ) -> anyhow::Result<()> {
        let path = self
            .ivars()
            .path
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!(t("error.url")))?;
        let s = self.ivars();
        s.storage
            .set(storage.clone())
            .map_err(|_| anyhow::anyhow!(t("error.tracking")))?;
        if let Err(error) = storage.save_last_document(path) {
            eprintln!("Could not save the last document path: {error:#}");
        }
        match storage.reader_preferences() {
            Ok(p) if p != s.prefs.get() => self.configure(p),
            Err(e) => eprintln!("Could not read reader settings: {e:#}"),
            _ => {}
        }
        if policy == crate::LibraryPolicy::ExistingOnly && !storage.contains_document(path)? {
            s.controls.show_add(true);
            return Ok(());
        }
        let progress = storage.open_document(path, s.document.page_count())?;
        if progress.page() != self.page() {
            self.go(progress.page());
        }
        s.progress
            .set(progress)
            .map_err(|_| anyhow::anyhow!(t("error.tracking")))
    }

    pub(super) fn detach(&self) {
        self.end_mouse_input();
        self.keep_awake(false);
        self.ivars().document.detach();
    }

    fn focus_document(&self) {
        let view = self.ivars().document.focus_view();
        if let Some(window) = view.window() {
            window.makeFirstResponder(Some(view));
        }
    }

    fn page(&self) -> usize {
        self.ivars().document.page()
    }

    fn keep_awake(&self, enabled: bool) {
        let mut activity = self.ivars().activity.borrow_mut();
        if enabled && activity.is_none() {
            *activity = Some(
                NSProcessInfo::processInfo().beginActivityWithOptions_reason(
                    NSActivityOptions::IdleDisplaySleepDisabled,
                    &ns("reader.activity"),
                ),
            );
        } else if !enabled && let Some(token) = activity.take() {
            // SAFETY: This token comes from beginActivity and is consumed once.
            unsafe {
                NSProcessInfo::processInfo().endActivity(&token);
            }
        }
    }

    fn configure(&self, p: Preferences) {
        let s = self.ivars();
        let old = s.prefs.replace(p);
        if p.mode != old.mode || p.wide != old.wide {
            s.step.set(0);
        }
        self.keep_awake(p.awake);
        s.controls.sidebar.sync(p, s.document.rtl());
        s.controls.set_direction(self.rtl());
        if p != old
            && p == (Preferences {
                numbers: p.numbers,
                awake: p.awake,
                ..old
            })
        {
            s.controls.badge.setHidden(!p.numbers);
        } else {
            self.resize();
        }
    }

    pub(super) fn resize(&self) {
        let s = self.ivars();
        let view = s.document.view();
        // SAFETY: The document view is installed directly in the window content view.
        let Some(root) = (unsafe { view.superview() }) else {
            return;
        };
        let size = root.bounds().size;
        s.controls.resize_header(size.width);
        s.controls.sidebar.resize();
        let width = size.width
            - if s.controls.sidebar.scroll.isHidden() {
                0.
            } else {
                sidebar::WIDTH
            };
        let page = self.page();
        s.rendering.set(true);
        view.setFrame(rect(
            0.,
            controls::HEIGHT,
            width,
            size.height - 2. * controls::HEIGHT,
        ));
        s.controls
            .badge
            .setFrame(rect((width - 144.) / 2., controls::HEIGHT + 8., 144., 18.));
        self.render(page);
    }

    fn rtl(&self) -> bool {
        match self.ivars().prefs.get().direction {
            Direction::Auto => self.ivars().document.rtl(),
            Direction::Rtl => true,
            Direction::Ltr => false,
        }
    }

    fn slider_position(&self, page: usize) -> usize {
        if self.rtl() {
            self.ivars().document.page_count() + 1 - page
        } else {
            page
        }
    }

    fn layout(&self, number: usize) -> Layout {
        let s = self.ivars();
        let prefs = s.prefs.get();
        let doc = &s.document;
        let wide = doc.wide(number);
        let mut page = number;
        let mut pair = false;
        // A cover or landscape sheet starts a new run of portrait pairs.
        if prefs.mode == Mode::Spreads && number > 1 && !wide {
            // Cache only group starts, never page contents. Extend on demand.
            let mut spreads = s.spreads.borrow_mut();
            while spreads.len() < number {
                let n = spreads.len() + 1;
                spreads.push(n);
                if n < doc.page_count() && !doc.wide(n) && !doc.wide(n + 1) {
                    spreads.push(n);
                }
            }
            page = spreads[number - 1];
            pair = spreads.get(page) == Some(&page);
        }
        let steps = if wide && prefs.wide == Wide::Split {
            2
        } else {
            1
        };
        Layout {
            prefs,
            rtl: self.rtl(),
            page,
            pair,
            step: s.step.get().min(steps - 1),
            steps,
            rotate: wide && prefs.wide == Wide::Rotate,
        }
    }

    pub(super) fn handle_navigation_key(
        &self,
        window: &NSWindow,
        event: &objc2_app_kit::NSEvent,
    ) -> bool {
        use objc2_app_kit::{
            NSCarriageReturnCharacter as RETURN, NSDownArrowFunctionKey as DOWN,
            NSEnterCharacter as ENTER, NSEventModifierFlags as Flags,
            NSLeftArrowFunctionKey as LEFT, NSPageDownFunctionKey as PAGE_DOWN,
            NSPageUpFunctionKey as PAGE_UP, NSRightArrowFunctionKey as RIGHT, NSTextInputClient,
            NSTextView, NSUpArrowFunctionKey as UP,
        };
        // Arrow and paging keys can carry Function and NumericPad on macOS.
        let flags = event.modifierFlags();
        if flags.intersects(Flags::Command | Flags::Control | Flags::Option) {
            return false;
        }
        let Some(chars) = event
            .charactersIgnoringModifiers()
            .filter(|s| s.length() == 1)
        else {
            return false;
        };
        let key = u32::from(chars.characterAtIndex(0));
        let shift = flags.contains(Flags::Shift);
        // Handle Return before AppKit ends field editing. Let input methods
        // commit or cancel marked text without triggering a search.
        if let Some(editor) = self.ivars().controls.search.currentEditor() {
            if editor
                .downcast_ref::<NSTextView>()
                .is_some_and(|view| view.hasMarkedText())
            {
                return false;
            }
            match key {
                RETURN | ENTER => self.find(shift),
                0x1b if !shift => self.focus_document(),
                _ => return false,
            }
            return true;
        }
        if shift {
            return false;
        }
        let forward = match key {
            RIGHT | DOWN | PAGE_DOWN => true,
            LEFT | UP | PAGE_UP => false,
            _ => return false,
        };
        // Leave text editing, form fields and settings controls to AppKit.
        let Some(responder) = window.firstResponder() else {
            return false;
        };
        if responder
            .downcast_ref::<objc2_app_kit::NSText>()
            .is_some_and(|text| text.isEditable())
            || !responder
                .downcast_ref::<NSView>()
                .is_some_and(|v| v.isDescendantOf(self.ivars().document.view()))
        {
            return false;
        }
        self.turn(forward);
        true
    }

    fn turn(&self, forward: bool) {
        let l = self.layout(self.page());
        let (page, step) = if forward {
            if l.step + 1 < l.steps {
                (l.page, l.step + 1)
            } else {
                (l.page + 1 + usize::from(l.pair), 0)
            }
        } else if l.step > 0 {
            (l.page, l.step - 1)
        } else if l.page > 1 {
            let prev = self.layout(l.page - 1);
            (prev.page, prev.steps - 1)
        } else {
            return;
        };
        if page <= self.ivars().document.page_count() {
            self.ivars().step.set(step);
            self.focus_document();
            self.render(page);
        }
    }

    fn render(&self, number: usize) {
        let s = self.ivars();
        s.rendering.set(true);
        let layout = self.layout(number);
        s.step.set(layout.step);
        s.document.layout(layout);
        s.rendering.set(false);
        self.update_page();
    }

    fn native_page_changed(&self) -> bool {
        let s = self.ivars();
        if s.rendering.get() {
            return false;
        }
        s.step.set(0);
        self.update_page();
        let p = s.prefs.get();
        p.wide != Wide::Keep || !matches!(p.mode, Mode::Continuous | Mode::Horizontal)
    }

    fn update_page(&self) {
        let s = self.ivars();
        if s.rendering.get() {
            return;
        }
        let number = self.page();
        if let Some(progress) = s.progress.get()
            && let Err(error) = progress.save(number)
        {
            eprintln!("Could not save reading progress: {error:#}");
        }
        let c = &s.controls;
        let l = self.layout(number);
        let count = s.document.page_count();
        c.page
            .setStringValue(&NSString::from_str(&number.to_string()));
        c.slider.setDoubleValue(self.slider_position(number) as f64);
        c.previous.setEnabled(l.page > 1 || l.step > 0);
        c.next
            .setEnabled(l.page + usize::from(l.pair) < count || l.step + 1 < l.steps);
        c.badge.setHidden(!l.prefs.numbers);
        let text = if l.pair {
            format!("{}–{} / {count}", l.page, l.page + 1)
        } else if l.steps > 1 {
            format!("{number} / {count}   ·   {} / {}", l.step + 1, l.steps)
        } else {
            format!("{number} / {count}")
        };
        c.badge.setStringValue(&NSString::from_str(&text));
    }

    fn go(&self, number: usize) {
        let s = self.ivars();
        if !(1..=s.document.page_count()).contains(&number) {
            return;
        }
        self.focus_document();
        s.step.set(0);
        self.render(number);
    }

    fn find(&self, backwards: bool) {
        let s = self.ivars();
        if !self.capabilities().search {
            return;
        }
        let query = s
            .controls
            .search
            .stringValue()
            .to_string()
            .trim()
            .to_owned();
        if !query.is_empty() && query == *s.query.borrow() {
            let count = s.document.match_count();
            if count > 0 {
                let offset = if backwards { count - 1 } else { 1 };
                let index = (s.index.get().unwrap_or(0) + offset) % count;
                s.index.set(Some(index));
                s.document.show_match(index);
                self.update_results();
            }
            return;
        }

        s.query.replace(query.clone());
        s.index.set(None);
        s.document.search(&query);
        self.results_changed();
    }

    fn results_changed(&self) {
        let s = self.ivars();
        if s.index.get().is_none() && s.document.match_count() > 0 {
            s.index.set(Some(0));
            s.document.show_match(0);
        }
        self.update_results();
    }

    fn update_results(&self) {
        let s = self.ivars();
        let count = s.document.match_count();
        let label = match count {
            _ if s.query.borrow().is_empty() => String::new(),
            0 if s.document.searching() => t("reader.searching").into(),
            0 => t("reader.noMatches").into(),
            _ => format!(
                "{} / {count}{}",
                s.index.get().unwrap_or(0) + 1,
                if s.document.searching() { "+" } else { "" }
            ),
        };
        s.controls
            .status
            .setStringValue(&NSString::from_str(&label));
        s.controls.back.setEnabled(count > 0);
        s.controls.forward.setEnabled(count > 0);
    }
}
