//! Native library browser. The reader and library share the main window.
use crate::fonts::Weight;
use crate::i18n::{ns, pages, t, text};
use crate::{Delegate, reader, storage::Entry, window::rect};
use objc2::{DefinedClass, MainThreadOnly, rc::Retained, sel};
use objc2_app_kit::*;
use objc2_foundation::{
    NSArray, NSObjectNSDelayedPerforming, NSPoint, NSRect, NSSize, NSString, NSURL, ns_string,
};

mod buttons;
mod covers;
mod progress;
pub(crate) use covers::Covers;

const SHELVES: [&str; 5] = [
    "library.home",
    "library.title",
    "library.continue",
    "library.favorites",
    "library.hidden",
];
const CLEAR: isize = -17;
const OPEN: isize = -16;
const ADD: isize = -15;
const SEARCH: isize = -1;
const READ: isize = -2;
const OPEN_FEATURE: isize = -8;
const FAVORITE: isize = -3;
const HIDE: isize = -4;
const REVEAL: isize = -5;
const PREV: isize = -6;
const NEXT: isize = -7;
const REMOVE: isize = -9;
const SHELF: isize = -10;
const LIMIT: usize = 24;
const INSPECTOR_WIDTH: f64 = 349.;
const INSPECTOR_TITLE: isize = -20;

impl Entry {
    fn title(&self) -> &str {
        self.path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(t("library.document"))
    }
    fn started(&self) -> bool {
        self.page > 1 && self.page < self.pages
    }
    fn matches(&self, shelf: usize, query: &str) -> bool {
        self.hidden == (shelf == 4)
            && match shelf {
                2 => self.started(),
                3 => self.favorite,
                _ => true,
            }
            && (query.is_empty() || self.path.to_string_lossy().to_lowercase().contains(query))
    }
    fn progress(&self) -> String {
        if self.last_opened.is_none() {
            return text("library.unread", &[("pages", pages(self.pages))]);
        }
        text(
            "library.progress",
            &[
                ("page", self.page.to_string()),
                ("total", self.pages.to_string()),
                (
                    "percent",
                    format!("{:.0}", 100. * self.page as f64 / self.pages as f64),
                ),
            ],
        )
    }
}

pub(super) struct Library {
    entries: Vec<Entry>,
    search: Retained<NSSearchField>,
    body: Retained<NSView>,
    shelf: usize,
    selected: Option<i64>,
    offset: usize,
    featured: Option<i64>,
    scroll: Option<Retained<NSScrollView>>,
    pending: Vec<(i64, Retained<NSButton>)>,
    scheduled: bool,
    error: bool,
}

impl Delegate {
    pub(super) fn import_selection(&self, urls: &NSArray<NSURL>) -> bool {
        match self.add_documents(urls) {
            Err(error) => {
                self.library_error(error);
                false
            }
            Ok((added, failed)) if !failed.is_empty() || added == 0 => {
                let alert = NSAlert::new(self.mtm());
                if failed.is_empty() {
                    alert.setMessageText(&ns("library.duplicate"));
                    alert.setInformativeText(&ns("library.duplicateHint"));
                } else {
                    alert.setMessageText(&NSString::from_str(&text(
                        "library.added",
                        &[
                            ("added", added.to_string()),
                            ("failed", failed.len().to_string()),
                        ],
                    )));
                    let mut details = failed[..failed.len().min(5)].join("\n");
                    if failed.len() > 5 {
                        details.push('\n');
                        details.push_str(&text(
                            "library.more",
                            &[("count", (failed.len() - 5).to_string())],
                        ));
                    }
                    alert.setInformativeText(&NSString::from_str(&details));
                }
                alert.runModal();
                added > 0
            }
            Ok(_) => true,
        }
    }

    pub(super) fn add_documents(
        &self,
        urls: &NSArray<NSURL>,
    ) -> anyhow::Result<(usize, Vec<String>)> {
        let mut documents = Vec::new();
        let mut failed = Vec::new();
        let progress = progress::ImportProgress::new(self, urls.count());
        for (index, url) in urls.to_vec().into_iter().enumerate() {
            // Release temporary document objects before processing the next file.
            objc2::rc::autoreleasepool(|_| {
                if let Some(progress) = &progress {
                    progress.update(index, &url);
                }
                let Some(path) = url.to_file_path() else {
                    failed.push(t("error.local").to_owned());
                    return;
                };
                match reader::page_count(&url) {
                    Ok(count) => documents.push((path, count)),
                    Err(reason) => failed.push(format!("{} — {reason}", path.display())),
                }
            });
        }
        if let Some(progress) = &progress {
            progress.finish_checks();
        }
        let storage = &self.ivars().storage;
        let added = storage.add_documents(&documents)?;
        if added > 0 {
            let entries = storage.entries()?;
            if let Some(lib) = self.ivars().library.borrow_mut().as_mut() {
                lib.entries = entries;
                lib.error = false;
                lib.shelf = 1;
                lib.selected = None;
                lib.offset = 0;
                lib.scroll = None;
                lib.search.setStringValue(ns_string!(""));
                lib.render(self);
            }
        }
        Ok((added, failed))
    }

    pub(super) fn show_library(&self) {
        let w = self.ivars().window.get().unwrap();
        w.setRepresentedURL(None);
        w.setTitle(ns_string!("ReadRichards"));

        let root =
            NSView::initWithFrame(NSView::alloc(self.mtm()), w.contentView().unwrap().bounds());
        let body = NSView::initWithFrame(NSView::alloc(self.mtm()), root.bounds());
        root.addSubview(&body);
        let search =
            NSSearchField::initWithFrame(NSSearchField::alloc(self.mtm()), rect(0., 0., 240., 26.));

        search.setSendsSearchStringImmediately(true);
        search.setTag(SEARCH);
        // SAFETY: The delegate owns the window and implements libraryAction:.
        unsafe {
            search.setTarget(Some(self));
            search.setAction(Some(sel!(libraryAction:)));
        }
        root.addSubview(&search);
        w.setContentView(Some(&root));
        let entries = self.ivars().storage.entries();
        if let Err(e) = &entries {
            eprintln!("Could not load library: {e:#}");
        }
        self.ivars().library.replace(Some(Library {
            error: entries.is_err(),
            entries: entries.unwrap_or_default(),
            body,
            search,
            shelf: 0,
            selected: None,
            offset: 0,
            featured: None,
            scroll: None,
            pending: Vec::new(),
            scheduled: false,
        }));
        self.refresh_library();
    }

    // AppKit can reserve space for a scrollbar after Home's initial layout.
    pub(super) fn sync_library_width(&self) {
        if let Ok(mut state) = self.ivars().library.try_borrow_mut()
            && let Some(lib) = state.as_mut()
            && let Some(scroll) = &lib.scroll
            && let Some(grid) = scroll.documentView()
            && grid.bounds().size.width != scroll.contentSize().width
        {
            lib.render(self);
        }
    }

    pub(super) fn refresh_library(&self) {
        if let Ok(mut state) = self.ivars().library.try_borrow_mut()
            && let Some(lib) = state.as_mut()
        {
            lib.render(self);
        }
    }

    pub(super) fn handle_library_action(&self, mut tag: isize, context_id: Option<i64>) {
        let mut state = self.ivars().library.borrow_mut();
        let Some(lib) = state.as_mut() else { return };
        if tag > 0 {
            lib.selected = Some(tag as i64);
            if NSApplication::sharedApplication(self.mtm())
                .currentEvent()
                .is_some_and(|e| e.r#type() == NSEventType::LeftMouseUp && e.clickCount() == 2)
            {
                tag = READ;
            }
        }
        match tag {
            SEARCH | -14..=-10 => {
                if tag != SEARCH {
                    lib.shelf = (SHELF - tag) as usize;
                    lib.search.setStringValue(ns_string!(""));
                }
                lib.selected = None;
                lib.offset = 0;
            }
            CLEAR => {
                let count = lib.entries.len();
                drop(state);
                if count > 0
                    && self.confirm_removal(
                        "library.clearPrompt",
                        &text("library.clearHint", &[("count", count.to_string())]),
                        "library.clearConfirm",
                    )
                {
                    if let Err(error) = self.ivars().storage.clear_library() {
                        self.library_error(error);
                        return;
                    }
                    self.ivars().covers.borrow_mut().clear();
                    if let Some(lib) = self.ivars().library.borrow_mut().as_mut() {
                        lib.entries.clear();
                        lib.featured = None;
                    }
                    // End search editing before returning to the empty Home shelf.
                    self.ivars().window.get().unwrap().makeFirstResponder(None);
                    self.handle_library_action(SHELF, None);
                }
                return;
            }
            NEXT => lib.offset += LIMIT,
            PREV => lib.offset = lib.offset.saturating_sub(LIMIT),
            OPEN_FEATURE | READ | REVEAL | FAVORITE | HIDE | REMOVE => {
                let target = if tag == OPEN_FEATURE {
                    tag = READ;
                    lib.featured
                } else {
                    context_id.or(lib.selected)
                };
                let Some(item) = lib.entries.iter_mut().find(|e| Some(e.id) == target) else {
                    return;
                };
                if tag == REMOVE {
                    let (id, path) = (item.id, item.path.clone());
                    drop(state);
                    if self.confirm_removal(
                        "library.removePrompt",
                        &text(
                            "library.removeHint",
                            &[("path", path.display().to_string())],
                        ),
                        "library.removeConfirm",
                    ) {
                        self.remove_entry(id, &path);
                    }
                    return;
                }
                if tag == READ || tag == REVEAL {
                    let Some(url) = NSURL::from_file_path(&item.path) else {
                        return;
                    };
                    drop(state);
                    if tag == READ {
                        self.open(&url);
                    } else {
                        NSWorkspace::sharedWorkspace()
                            .activateFileViewerSelectingURLs(&NSArray::from_slice(&[&*url]));
                    }
                    return;
                }
                let favorite = item.favorite ^ (tag == FAVORITE);
                let hidden = item.hidden ^ (tag == HIDE);
                if let Err(e) = self.ivars().storage.save_flags(item.id, favorite, hidden) {
                    drop(state);
                    self.library_error(e);
                    return;
                }
                item.favorite = favorite;
                item.hidden = hidden;
            }
            _ => {}
        }
        if matches!(tag, SEARCH | PREV | NEXT | -14..=-10) {
            lib.scroll = None;
        }
        lib.render(self);
    }

    fn library_error(&self, error: anyhow::Error) {
        let alert = NSAlert::new(self.mtm());
        alert.setMessageText(&ns("library.updateError"));
        alert.setInformativeText(&NSString::from_str(&error.to_string()));
        alert.runModal();
    }

    fn confirm_removal(&self, prompt: &'static str, hint: &str, confirm: &'static str) -> bool {
        let alert = NSAlert::new(self.mtm());
        alert.setMessageText(&ns(prompt));
        alert.setInformativeText(&NSString::from_str(hint));
        alert
            .addButtonWithTitle(&ns("dialog.cancel"))
            .setKeyEquivalent(ns_string!("\r"));
        alert
            .addButtonWithTitle(&ns(confirm))
            .setHasDestructiveAction(true);
        alert.runModal() == NSAlertSecondButtonReturn
    }

    fn remove_entry(&self, id: i64, path: &std::path::Path) {
        if let Err(error) = self.ivars().storage.remove_document(id, path) {
            self.library_error(error);
            return;
        }
        if let Some(lib) = self.ivars().library.borrow_mut().as_mut() {
            lib.entries.retain(|e| e.id != id || e.path != path);
            self.ivars().covers.borrow_mut().remove(id);
            lib.render(self);
        }
    }
}

fn context_menu(d: &Delegate, entry: &Entry) -> Retained<NSMenu> {
    let menu = NSMenu::new(d.mtm());
    menu.setAutoenablesItems(false);
    let id = objc2_foundation::NSNumber::new_i64(entry.id);
    let available = entry.path.is_file();
    for (tag, title) in [
        (READ, t("library.read")),
        (
            FAVORITE,
            if entry.favorite {
                t("library.unfavorite")
            } else {
                t("library.favorite")
            },
        ),
        (
            HIDE,
            if entry.hidden {
                t("library.unhide")
            } else {
                t("library.hide")
            },
        ),
        (REVEAL, t("library.reveal")),
        (REMOVE, t("library.remove")),
    ] {
        if tag == REMOVE {
            menu.addItem(&NSMenuItem::separatorItem(d.mtm()));
        }
        // SAFETY: The delegate outlives the menu. The immutable ID targets the
        // clicked document even when the inspector shows another selection.
        let item = unsafe {
            let item = NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(d.mtm()),
                &NSString::from_str(title),
                Some(sel!(libraryMenuAction:)),
                ns_string!(""),
            );
            item.setTarget(Some(d));
            item.setRepresentedObject(Some(&id));
            item
        };
        item.setTag(tag);
        item.setEnabled(available || !matches!(tag, READ | REVEAL));
        menu.addItem(&item);
    }
    menu
}

fn panel(parent: &NSView, frame: NSRect, color: &NSColor, radius: f64) -> Retained<NSBox> {
    let view = NSBox::initWithFrame(NSBox::alloc(parent.mtm()), frame);
    view.setBoxType(NSBoxType::Custom);
    view.setTitlePosition(NSTitlePosition::NoTitle);
    view.setBorderWidth(0.);
    view.setCornerRadius(radius);
    view.setFillColor(color);
    parent.addSubview(&view);
    view
}

fn label(
    d: &Delegate,
    parent: &NSView,
    frame: NSRect,
    text: &str,
    size: u8,
    weight: Weight,
) -> Retained<NSTextField> {
    let field = NSTextField::labelWithString(&NSString::from_str(text), parent.mtm());
    field.setFrame(frame);
    field.setLineBreakMode(NSLineBreakMode::ByTruncatingMiddle);
    field.setFont(Some(&d.ivars().fonts.get(weight, size)));
    if weight == Weight::Regular {
        field.setTextColor(Some(&NSColor::secondaryLabelColor()));
    }
    field.setToolTip(Some(&NSString::from_str(text)));
    parent.addSubview(&field);
    field
}

fn button(
    parent: &NSView,
    delegate: &Delegate,
    frame: NSRect,
    title: &str,
    tag: isize,
) -> Retained<NSButton> {
    let action = match tag {
        OPEN => sel!(chooseDocument:),
        ADD => sel!(addToLibrary:),
        _ => sel!(libraryAction:),
    };
    let symbol = match tag {
        OPEN => "folder",
        ADD => "plus",
        READ => "book",
        FAVORITE => "heart",
        HIDE => "eye.slash",
        REVEAL => "folder",
        REMOVE | CLEAR => "trash",
        PREV => "chevron.left",
        NEXT => "chevron.right",
        _ => "",
    };
    let b = if symbol.is_empty() {
        NSButton::initWithFrame(NSButton::alloc(parent.mtm()), frame)
    } else {
        buttons::flat(parent.mtm(), frame)
    };
    b.setTitle(&NSString::from_str(title));
    // SAFETY: These actions accept one sender and the delegate outlives the window.
    unsafe {
        b.setTarget(Some(delegate));
        b.setAction(Some(action));
    }
    b.setTag(tag);
    b.setBordered(false);
    b.setRefusesFirstResponder(true);
    if !symbol.is_empty() {
        set_symbol(&b, symbol);
        b.setImagePosition(if tag == NEXT {
            NSCellImagePosition::ImageRight
        } else {
            NSCellImagePosition::ImageLeft
        });
        b.setImageHugsTitle(true);
        b.setAlignment(NSTextAlignment::Center);
        let (weight, size) = if matches!(tag, OPEN | ADD | READ) {
            (Weight::SemiBold, 13)
        } else {
            (Weight::Medium, 12)
        };
        b.setFont(Some(&delegate.ivars().fonts.get(weight, size)));
        if tag == ADD {
            b.setContentTintColor(Some(&NSColor::blackColor()));
        } else {
            b.setContentTintColor(Some(&NSColor::labelColor()));
        }
    }
    parent.addSubview(&b);
    b
}

fn set_symbol(button: &NSButton, name: &str) {
    let icon = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(name),
        None,
    );
    button.setImage(icon.as_deref());
}

fn columns(width: f64) -> usize {
    ((width - 30.) / 136.).floor().max(2.) as usize
}

fn accent() -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(0.97, 0.45, 0.31, 1.)
}

fn progress(parent: &NSView, x: f64, y: f64, width: f64, item: &Entry) {
    panel(
        parent,
        rect(x, y, width, 4.),
        &NSColor::separatorColor(),
        2.,
    );
    if item.last_opened.is_none() {
        return;
    }
    panel(
        parent,
        rect(x, y, width * item.page as f64 / item.pages as f64, 4.),
        &accent(),
        2.,
    );
}

impl Library {
    fn schedule(&mut self, d: &Delegate) {
        if !self.scheduled && !self.pending.is_empty() {
            self.scheduled = true;
            // SAFETY: The delegate implements loadCover: and checks for a live library.
            unsafe {
                d.performSelector_withObject_afterDelay(sel!(loadCover:), None, 0.0);
            }
        }
    }

    // Render one first page per run loop turn, only for the current shelf page.
    pub(super) fn load_cover(&mut self, d: &Delegate) {
        self.scheduled = false;
        if let Some((id, b)) = self.pending.pop()
            && let Some(item) = self.entries.iter().find(|e| e.id == id)
            && let Some(key) = Covers::key(item)
            && let Some(url) = NSURL::from_file_path(&item.path)
            && let Some(image) = reader::cover(&url)
        {
            b.setImage(Some(&image));
            // The inspector, feature and grid may all show the same book.
            self.pending.retain(|(other, button)| {
                if *other == id {
                    button.setImage(Some(&image));
                }
                *other != id
            });
            d.ivars().covers.borrow_mut().insert(id, key, image);
        }
        self.schedule(d);
    }

    fn cover(
        &mut self,
        parent: &NSView,
        d: &Delegate,
        frame: NSRect,
        index: usize,
    ) -> Retained<NSMenu> {
        let item = &self.entries[index];
        let b = button(parent, d, frame, "", item.id as isize);
        let menu = context_menu(d, item);
        // SAFETY: Each action is bound to the application delegate.
        unsafe {
            b.setMenu(Some(&menu));
        }
        b.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
        b.setImagePosition(NSCellImagePosition::ImageOnly);
        b.setToolTip(Some(&NSString::from_str(&text(
            "library.coverHint",
            &[("path", item.path.display().to_string())],
        ))));
        let key = Covers::key(item);
        if let Some(image) = key
            .as_ref()
            .and_then(|k| d.ivars().covers.borrow_mut().get(k))
        {
            b.setImage(Some(&image));
        } else {
            let fallback = NSImage::imageWithSystemSymbolName_accessibilityDescription(
                ns_string!("doc.richtext"),
                Some(&NSString::from_str(item.title())),
            );
            b.setImage(fallback.as_deref());
            if key.is_some() {
                self.pending.push((item.id, b));
            }
        }
        menu
    }
}

impl Library {
    fn render(&mut self, d: &Delegate) {
        let root = self.body.clone();
        let bounds = d
            .ivars()
            .window
            .get()
            .unwrap()
            .contentView()
            .unwrap()
            .bounds();
        d.ivars()
            .window
            .get()
            .unwrap()
            .setSubtitle(&ns("library.title"));
        self.search
            .setPlaceholderString(Some(&ns("library.search")));
        root.setFrame(bounds);
        root.setSubviews(&NSArray::new());
        self.pending.clear();
        let (w, h) = (bounds.size.width, bounds.size.height);
        let side = if w >= 800. { 156. } else { 0. };
        let top = if side > 0. { h - 56. } else { h - 96. };
        let inspector = if w >= 960. && h >= 540. {
            INSPECTOR_WIDTH
        } else {
            0.
        };
        let add = self.header(d, side, top);
        let query = self.search.stringValue().to_string().trim().to_lowercase();
        let mut items: Vec<_> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.matches(self.shelf, &query))
            .map(|(i, _)| i)
            .collect();
        if items.is_empty() {
            self.empty(d, side, top, query.is_empty(), &add);
            self.scroll = None;
            self.selected = None;
            return;
        }
        if self.shelf == 1 {
            items.sort_by_key(|&i| std::cmp::Reverse(self.entries[i].id));
        }
        let home = self.shelf == 0 && query.is_empty();
        let featured = items
            .iter()
            .copied()
            .find(|&i| self.entries[i].started())
            .filter(|_| home)
            .unwrap_or(items[0]);
        let selected = items
            .iter()
            .copied()
            .find(|&i| Some(self.entries[i].id) == self.selected)
            .unwrap_or(featured);
        self.selected = Some(self.entries[selected].id);
        self.featured = Some(self.entries[featured].id);
        let width = w - side - inspector;
        if inspector > 0. {
            self.details(&root, d, selected, w - inspector, top);
        }
        let hero = home || inspector == 0.;
        if home {
            if inspector > 0. || items.len() == 1 {
                items.retain(|&i| i != featured);
            }
            items.sort_by_key(|&i| std::cmp::Reverse(self.entries[i].id));
        }
        let head = if hero {
            if inspector > 0. { 246. } else { 252. }
        } else {
            0.
        };
        self.offset = self
            .offset
            .min(items.len().saturating_sub(1) / LIMIT * LIMIT);
        let page = &items[self.offset..(self.offset + LIMIT).min(items.len())];

        let scroll =
            NSScrollView::initWithFrame(NSScrollView::alloc(d.mtm()), rect(side, 0., width, top));
        // Autohiding can briefly reserve a legacy scrollbar before the grid is attached.
        // Check the full width first, then account for any columns lost to the scrollbar.
        let grid_height = |width| head + 62. + page.len().div_ceil(columns(width)) as f64 * 232.;
        scroll.setHasVerticalScroller(grid_height(width) > top);
        scroll.setDrawsBackground(false);
        root.addSubview(&scroll);
        scroll.tile();
        let width = scroll.contentSize().width;
        let height = grid_height(width).max(top);
        let grid = NSView::initWithFrame(NSView::alloc(d.mtm()), rect(0., 0., width, height));
        if hero {
            let index = if inspector > 0. { featured } else { selected };
            self.feature(d, &grid, index, head, inspector == 0.);
        }
        if !page.is_empty() {
            self.cards(d, &grid, &items, head, home);
        }
        scroll.setDocumentView(Some(&grid));
        let mut y = height - top;
        if inspector > 0.
            && let Some(old) = &self.scroll
        {
            let previous = old.documentVisibleRect();
            let from_top = old.documentView().unwrap().bounds().size.height
                - previous.origin.y
                - previous.size.height;
            y = (y - from_top).max(0.);
        }
        grid.scrollPoint(NSPoint::new(0., y));
        self.scroll = Some(scroll);
        self.pending.reverse();
        self.schedule(d);
    }

    fn header(&self, d: &Delegate, side: f64, top: f64) -> Retained<NSButton> {
        let root = self.body.clone();
        let NSSize {
            width: w,
            height: h,
        } = root.bounds().size;
        panel(
            &root,
            rect(0., 0., w, h),
            &NSColor::underPageBackgroundColor(),
            0.,
        );
        panel(
            &root,
            rect(0., top, w, h - top),
            &NSColor::windowBackgroundColor(),
            0.,
        );
        if side > 0. {
            panel(
                &root,
                rect(0., 0., side, h),
                &NSColor::windowBackgroundColor(),
                0.,
            );
            panel(
                &root,
                rect(side - 1., 0., 1., h),
                &NSColor::separatorColor(),
                0.,
            );
            label(
                d,
                &root,
                rect(19., h - 38., 130., 22.),
                "ReadRichards",
                16,
                Weight::ExtraBold,
            );
        }
        let clear_frame = if side > 0. {
            rect(10., 12., side - 20., 32.)
        } else {
            rect(w - 40., top + 6., 32., 32.)
        };
        let clear = button(&root, d, clear_frame, t("library.clear"), CLEAR);
        clear.setHasDestructiveAction(true);
        clear.setEnabled(!self.entries.is_empty());
        clear.setContentTintColor(Some(&NSColor::systemRedColor()));
        clear.setToolTip(Some(&ns("library.clear")));
        if side == 0. {
            clear.setImagePosition(NSCellImagePosition::ImageOnly);
        }
        let tab_width = (w - 56.) / SHELVES.len() as f64;
        for (i, name) in SHELVES.iter().enumerate() {
            let frame = if side > 0. {
                rect(10., h - 96. - i as f64 * 39., side - 20., 32.)
            } else {
                rect(8. + i as f64 * tab_width, top + 6., tab_width, 32.)
            };
            if i == self.shelf {
                panel(&root, frame, &accent().colorWithAlphaComponent(0.20), 7.);
            }
            let mut inset = frame;
            if side > 0. {
                inset.origin.x += 9.;
                inset.size.width -= 16.;
            }
            let b = button(&root, d, inset, t(name), SHELF - i as isize);
            let weight = if i == self.shelf {
                Weight::Bold
            } else {
                Weight::Medium
            };
            b.setFont(Some(&d.ivars().fonts.get(weight, 13)));
            if side > 0. {
                let symbol = ["house", "books.vertical", "clock", "heart", "eye.slash"][i];
                let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
                    &NSString::from_str(symbol),
                    None,
                );
                b.setImage(image.as_deref());
                b.setImagePosition(NSCellImagePosition::ImageLeft);
                b.setAlignment(NSTextAlignment::Left);
            }
        }
        // The shelf is already highlighted in the navigation row on narrow windows.
        let search_left = if w - side >= 620. {
            label(
                d,
                &root,
                rect(side + 20., h - 39., 100., 24.),
                t(SHELVES[self.shelf]),
                17,
                Weight::ExtraBold,
            );
            side + 124.
        } else {
            side + 12.
        };
        let add_x = w - 158.;
        let open_x = add_x - 168.;
        let available = open_x - 16. - search_left;
        let sw = available.min(440.);
        self.search
            .setFont(Some(&d.ivars().fonts.get(Weight::Regular, 13)));
        self.search
            .setFrame(rect(search_left + (available - sw) / 2., h - 41., sw, 26.));
        let open = button(
            &root,
            d,
            rect(open_x, h - 45., 158., 34.),
            t("library.open"),
            OPEN,
        );
        open.setToolTip(Some(&ns("library.openHint")));
        let add = button(
            &root,
            d,
            rect(add_x, h - 45., 146., 34.),
            t("library.add"),
            ADD,
        );
        add.setToolTip(Some(&ns("library.addHint")));
        add
    }

    fn empty(&self, d: &Delegate, side: f64, top: f64, no_query: bool, add: &NSButton) {
        let root = self.body.clone();
        let w = root.bounds().size.width;
        let message = if self.error {
            t("library.loadError")
        } else if !no_query {
            t("library.noResults")
        } else if self.shelf <= 1 {
            t("library.empty")
        } else {
            [
                "",
                "",
                t("library.noProgress"),
                t("library.noFavorites"),
                t("library.noHidden"),
            ][self.shelf]
        };
        let mid = side + (w - side) / 2.;
        let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
            ns_string!("books.vertical"),
            None,
        );
        let icon = NSImageView::initWithFrame(
            NSImageView::alloc(d.mtm()),
            rect(mid - 30., top / 2. + 8., 60., 60.),
        );
        icon.setImage(image.as_deref());
        icon.unregisterDraggedTypes();
        icon.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
        icon.setContentTintColor(Some(&accent()));
        root.addSubview(&icon);
        label(
            d,
            &root,
            rect(side, top / 2. - 36., w - side, 30.),
            message,
            21,
            Weight::ExtraBold,
        )
        .setAlignment(NSTextAlignment::Center);
        if self.shelf <= 1 && no_query {
            add.setKeyEquivalent(ns_string!("\r"));
            label(
                d,
                &root,
                rect(side, top / 2. - 64., w - side, 22.),
                t("library.emptyHint"),
                14,
                Weight::Regular,
            )
            .setAlignment(NSTextAlignment::Center);
        }
    }

    fn feature(&mut self, d: &Delegate, grid: &NSView, index: usize, head: f64, compact: bool) {
        let NSSize { width, height } = grid.bounds().size;
        let y = height - head;
        panel(
            grid,
            rect(20., y, width - 40., head - 20.),
            &NSColor::windowBackgroundColor(),
            14.,
        );
        self.cover(
            grid,
            d,
            rect(width - 176., y + 18., 132., head - 56.),
            index,
        );
        let item = &self.entries[index];
        let text_width = width - 238.;
        let base = height - 62.;
        label(
            d,
            grid,
            rect(44., base, text_width, 18.),
            if item.page > 1 {
                t("library.continueHeading")
            } else {
                t("library.ready")
            },
            11,
            Weight::Regular,
        );
        label(
            d,
            grid,
            rect(44., base - 40., text_width, 36.),
            item.title(),
            26,
            Weight::Bold,
        );
        label(
            d,
            grid,
            rect(44., base - 65., text_width, 20.),
            &item.progress(),
            13,
            Weight::Regular,
        );
        let available = item.path.is_file();
        let read = button(
            grid,
            d,
            rect(44., base - 108., 176., 34.),
            if !available {
                t("library.unavailable")
            } else if item.page > 1 {
                t("library.resume")
            } else {
                t("library.read")
            },
            READ,
        );
        read.setEnabled(available);
        // The Home feature can differ from the current inspector selection.
        read.setTag(if Some(item.id) == self.selected {
            READ
        } else {
            OPEN_FEATURE
        });
        if compact {
            self.actions(grid, d, index, NSPoint::new(40., y + 12.), text_width, true);
        }
        progress(grid, 30., y, width - 60., item);
    }

    fn cards(&mut self, d: &Delegate, grid: &NSView, items: &[usize], head: f64, home: bool) {
        let NSSize { width, height } = grid.bounds().size;
        let columns = columns(width);
        let page = &items[self.offset..(self.offset + LIMIT).min(items.len())];
        let y = height - head - 44.;
        label(
            d,
            grid,
            rect(22., y, width - 190., 25.),
            if home {
                t("library.recent")
            } else {
                t("library.documents")
            },
            18,
            Weight::ExtraBold,
        );
        if items.len() > LIMIT {
            button(
                grid,
                d,
                rect(width - 176., y - 2., 78., 30.),
                t("library.previous"),
                PREV,
            )
            .setEnabled(self.offset > 0);
            button(
                grid,
                d,
                rect(width - 92., y - 2., 68., 30.),
                t("library.next"),
                NEXT,
            )
            .setEnabled(self.offset + LIMIT < items.len());
        }
        let step = (width - 28.) / columns as f64;
        for (n, &i) in page.iter().enumerate() {
            let x = 14. + (n % columns) as f64 * step;
            let bottom = y - 234. - (n / columns) as f64 * 232.;
            let card = panel(
                grid,
                rect(x + 5., bottom + 49., step - 10., 172.),
                &NSColor::windowBackgroundColor(),
                8.,
            );
            if Some(self.entries[i].id) == self.selected {
                let color = NSColor::controlAccentColor();
                card.setFillColor(&color.colorWithAlphaComponent(0.14));
                card.setBorderColor(&color);
                card.setBorderWidth(1.5);
            }
            let menu = self.cover(grid, d, rect(x + 10., bottom + 57., step - 20., 158.), i);
            let item = &self.entries[i];
            progress(grid, x + 9., bottom + 51., step - 18., item);
            let title = label(
                d,
                grid,
                rect(x + 6., bottom + 26., step - 12., 19.),
                item.title(),
                13,
                Weight::Bold,
            );
            title.setToolTip(Some(&NSString::from_str(&item.path.to_string_lossy())));
            let info = if item.path.is_file() {
                let mut info = pages(item.pages);
                if item.last_opened.is_none() {
                    info = text("library.unreadCard", &[("pages", info)]);
                }
                if item.favorite {
                    info.insert_str(0, "♥  ");
                }
                info
            } else {
                t("library.unavailable").into()
            };
            let metadata = label(
                d,
                grid,
                rect(x + 6., bottom + 8., step - 12., 17.),
                &info,
                11,
                Weight::Regular,
            );
            // SAFETY: The card labels share their cover's document menu.
            unsafe {
                title.setMenu(Some(&menu));
                metadata.setMenu(Some(&menu));
            }
        }
    }

    fn actions(
        &self,
        parent: &NSView,
        d: &Delegate,
        index: usize,
        origin: NSPoint,
        width: f64,
        compact: bool,
    ) {
        let NSPoint { x, y } = origin;
        let item = &self.entries[index];
        let titles = [
            if item.favorite {
                t("library.favorited")
            } else {
                t("library.mark")
            },
            if item.hidden {
                t("library.unhide")
            } else {
                t("library.hide")
            },
            if compact {
                t("library.revealShort")
            } else {
                t("library.reveal")
            },
        ];
        let step = (width / 3.).min(110.);
        let remove = button(
            parent,
            d,
            rect(x, y, width.min(3. * step), 30.),
            t("library.remove"),
            REMOVE,
        );
        remove.setHasDestructiveAction(true);
        remove.setContentTintColor(Some(&NSColor::systemRedColor()));
        for (n, tag) in [FAVORITE, HIDE, REVEAL].into_iter().enumerate() {
            let frame = if compact {
                rect(x + n as f64 * step, y + 34., step, 30.)
            } else if tag == REVEAL {
                rect(x, y + 34., width, 30.)
            } else {
                rect(x + n as f64 * width / 2., y + 68., width / 2., 30.)
            };
            let b = button(parent, d, frame, titles[n], tag);
            if tag == FAVORITE && item.favorite {
                set_symbol(&b, "heart.fill");
            }
            if tag == HIDE && item.hidden {
                set_symbol(&b, "eye");
            }
            if tag == REVEAL {
                b.setEnabled(item.path.is_file());
            }
        }
    }

    fn details(&mut self, parent: &NSView, d: &Delegate, index: usize, x: f64, top: f64) {
        const FOOTER: f64 = 118.;
        const INSET: f64 = 16.;
        panel(
            parent,
            rect(x, 0., INSPECTOR_WIDTH, top),
            &NSColor::windowBackgroundColor(),
            0.,
        );
        self.actions(
            parent,
            d,
            index,
            NSPoint::new(x + 12., 10.),
            INSPECTOR_WIDTH - 24.,
            false,
        );

        // Keep the actions visible when a long title needs more vertical space.
        let viewport = top - FOOTER;
        let scroll = NSScrollView::initWithFrame(
            NSScrollView::alloc(d.mtm()),
            rect(x, FOOTER, INSPECTOR_WIDTH, viewport),
        );
        scroll.setDrawsBackground(false);
        parent.addSubview(&scroll);
        let title = NSTextField::wrappingLabelWithString(
            &NSString::from_str(self.entries[index].title()),
            d.mtm(),
        );
        title.setTag(INSPECTOR_TITLE);
        title.setFont(Some(&d.ivars().fonts.get(Weight::Bold, 18)));
        title.setLineBreakMode(NSLineBreakMode::ByWordWrapping);
        title.setMaximumNumberOfLines(0);
        let title_height = |width| {
            title
                .cell()
                .unwrap()
                .cellSizeForBounds(rect(0., 0., width, 10000.))
                .height
                .ceil()
                .max(25.)
        };
        // Let short windows fit a second title line before enabling scrolling.
        let full_height = title_height(INSPECTOR_WIDTH - 2. * INSET);
        let details_height = |height| 52. + height + 185. + 8.;
        let cover_height = (viewport - details_height(full_height)).clamp(76., 136.);
        let title_offset = cover_height + 52.;
        scroll.setHasVerticalScroller(cover_height + details_height(full_height) > viewport);
        scroll.tile();
        let content_width = scroll.contentSize().width;
        let width = content_width - 2. * INSET;
        let height = if scroll.hasVerticalScroller() {
            title_height(width)
        } else {
            full_height
        };
        let top = (cover_height + details_height(height)).max(viewport);
        let content =
            NSView::initWithFrame(NSView::alloc(d.mtm()), rect(0., 0., content_width, top));
        scroll.setDocumentView(Some(&content));
        content.scrollPoint(NSPoint::new(0., top - viewport));
        let parent = &*content;
        let x = INSET;
        self.cover(
            parent,
            d,
            rect(x + 2., top - 20. - cover_height, 100., cover_height),
            index,
        );
        let item = &self.entries[index];
        label(
            d,
            parent,
            rect(x, top - title_offset + 2., width, 17.),
            &item
                .path
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_uppercase(),
            11,
            Weight::Regular,
        );
        let below = top - title_offset - height;
        title.setFrame(rect(x, below, width, height));
        parent.addSubview(&title);
        label(
            d,
            parent,
            rect(x, below - 23., width, 20.),
            &item.progress(),
            12,
            Weight::Regular,
        );
        progress(parent, x, below - 33., width, item);
        let available = item.path.is_file();
        button(
            parent,
            d,
            rect(x, below - 83., width, 34.),
            if available {
                t("library.read")
            } else {
                t("library.unavailable")
            },
            READ,
        )
        .setEnabled(available);
        label(
            d,
            parent,
            rect(x, below - 115., width, 18.),
            t("library.lastOpened"),
            11,
            Weight::Regular,
        );
        label(
            d,
            parent,
            rect(x, below - 135., width, 20.),
            item.last_opened.as_deref().unwrap_or(t("library.never")),
            13,
            Weight::Medium,
        );
        label(
            d,
            parent,
            rect(x, below - 165., width, 18.),
            t("library.location"),
            11,
            Weight::Regular,
        );
        label(
            d,
            parent,
            rect(x, below - 185., width, 20.),
            &item.path.to_string_lossy(),
            12,
            Weight::Medium,
        );
    }
}

#[cfg(test)]
pub(super) fn check_library(d: &Delegate) {
    let w = d.ivars().window.get().unwrap();
    assert_eq!(w.subtitle().to_string(), "Library");
    let root = w.contentView().unwrap();
    let click = |tag| {
        let b = root
            .viewWithTag(tag)
            .unwrap_or_else(|| panic!("Missing button {tag}"))
            .downcast::<NSButton>()
            .unwrap();
        assert!(b.isEnabled());
        unsafe {
            b.performClick(None);
        }
    };
    let selected = || d.ivars().library.borrow().as_ref().unwrap().selected;
    let id = selected().unwrap();
    d.ivars()
        .library
        .borrow_mut()
        .as_mut()
        .unwrap()
        .load_cover(d);
    let entry = d.ivars().storage.entries().unwrap().pop().unwrap();
    let key = Covers::key(&entry).unwrap();
    let cached = d.ivars().covers.borrow_mut().get(&key).unwrap();
    let dir = d.ivars().storage.cover_dir();
    covers::check_cache(entry, cached.clone());
    crate::smoke::check_language(d, crate::i18n::Language::Tr);
    assert_eq!(selected(), Some(id));
    assert_eq!(
        root.viewWithTag(ADD)
            .unwrap()
            .downcast::<NSButton>()
            .unwrap()
            .title(),
        ns("library.add")
    );
    crate::smoke::check_language(d, crate::i18n::Language::En);
    click(FAVORITE);
    click(SHELF - 3);
    assert_eq!(selected(), Some(id));
    click(HIDE);
    assert_eq!(selected(), None);
    click(SHELF - 4);
    assert_eq!(selected(), Some(id));
    let menu = root.viewWithTag(id as isize).unwrap().menu().unwrap();
    assert_eq!(
        menu.itemWithTag(HIDE).unwrap().title().to_string(),
        "Unhide"
    );
    menu.performActionForItemAtIndex(menu.indexOfItemWithTag(HIDE));
    click(SHELF - 2);
    assert_eq!(selected(), Some(id));
    let search = d.ivars().library.borrow().as_ref().unwrap().search.clone();
    search.setStringValue(ns_string!("missing"));
    d.handle_library_action(search.tag(), None);
    assert_eq!(selected(), None);
    search.setStringValue(ns_string!("SAMPLE"));
    d.handle_library_action(search.tag(), None);
    assert_eq!(selected(), Some(id));
    let menu = root.viewWithTag(id as isize).unwrap().menu().unwrap();
    assert!(menu.itemWithTag(REVEAL).unwrap().isEnabled());
    menu.performActionForItemAtIndex(menu.indexOfItemWithTag(READ));
    assert!(d.ivars().library.borrow().is_none());
    let reader = d.ivars().reader.borrow().clone().unwrap();
    reader.check_reset(2);
    reader.check_home();

    assert!(
        d.ivars()
            .library
            .borrow()
            .as_ref()
            .unwrap()
            .pending
            .is_empty()
    );
    assert!(std::ptr::eq(
        &*cached,
        &*d.ivars().covers.borrow_mut().get(&key).unwrap()
    ));
    let home = w.contentView().unwrap();
    let read = home
        .viewWithTag(READ)
        .unwrap()
        .downcast::<NSButton>()
        .unwrap();
    unsafe {
        read.performClick(None);
    }
    let reader = d.ivars().reader.borrow().clone().unwrap();
    reader.check_reset(2);
    // Simulate launching with an empty memory cache and existing thumbnails.
    d.ivars().covers.replace(Covers::new(dir.clone()));
    reader.check_home();
    assert!(
        d.ivars()
            .library
            .borrow()
            .as_ref()
            .unwrap()
            .pending
            .is_empty()
    );
    let from_disk = d.ivars().covers.borrow_mut().get(&key).unwrap();
    assert_eq!(cached.size(), from_disk.size());

    let entry = d.ivars().storage.entries().unwrap().pop().unwrap();
    let source = std::fs::read(&entry.path).unwrap();
    let root = w.contentView().unwrap();
    let remove = root
        .viewWithTag(REMOVE)
        .unwrap()
        .downcast::<NSButton>()
        .unwrap();
    answer_removal(d, NSAlertFirstButtonReturn);
    unsafe {
        remove.performClick(None);
    }
    d.ivars().storage.check_saved(2);
    assert_eq!(selected(), Some(id));
    let menu = root.viewWithTag(id as isize).unwrap().menu().unwrap();
    answer_removal(d, NSAlertSecondButtonReturn);
    menu.performActionForItemAtIndex(menu.indexOfItemWithTag(REMOVE));
    assert_eq!(selected(), None);
    assert!(d.ivars().storage.entries().unwrap().is_empty());
    assert_eq!(std::fs::read(&entry.path).unwrap(), source);
    assert!(!dir.join(&key).exists());
    assert!(d.ivars().covers.borrow_mut().get(&key).is_none());
    assert!(d.open(&NSURL::from_file_path(&entry.path).unwrap()));
    d.ivars().storage.check_saved(1);
    let reader = d.ivars().reader.borrow().clone().unwrap();
    reader.check_home();
}

#[cfg(test)]
fn answer_removal(d: &Delegate, code: NSModalResponse) {
    // SAFETY: Reply only in the upcoming test alert's modal run loop.
    unsafe {
        d.performSelector_withObject_afterDelay_inModes(
            sel!(answerRemoval:),
            Some(&objc2_foundation::NSNumber::new_i64(code as i64)),
            0.05,
            &NSArray::from_slice(&[NSModalPanelRunLoopMode]),
        );
    }
}

#[cfg(test)]
fn check_inspector(d: &Delegate, id: isize, size: NSSize) {
    let mut state = d.ivars().library.borrow_mut();
    let lib = state.as_mut().unwrap();
    let index = lib.entries.iter().position(|e| e.id == id as i64).unwrap();
    let original = lib.entries[index].path.clone();
    for name in [
        "A Very Long Book Title With Several Words - Volume 006".to_string(),
        "W".repeat(180),
    ] {
        lib.entries[index].path = format!("{name}.pdf").into();
        lib.render(d);
        let title = lib
            .body
            .viewWithTag(INSPECTOR_TITLE)
            .unwrap()
            .downcast::<NSTextField>()
            .unwrap();
        let scroll = title.enclosingScrollView().unwrap();
        assert_eq!(scroll.frame().size.width, 349.);
        assert_eq!(scroll.frame().origin.x + 349., size.width);
        assert_eq!(title.stringValue().to_string(), name);
        assert_eq!(title.lineBreakMode(), NSLineBreakMode::ByWordWrapping);
        assert_eq!(title.maximumNumberOfLines(), 0);
        assert!(title.frame().size.height > 25., "{:?}", title.frame());
        let content = scroll.documentView().unwrap();
        let read = content.viewWithTag(READ).unwrap().frame();
        assert!(read.origin.y + read.size.height < title.frame().origin.y);
        assert!(
            content
                .subviews()
                .to_vec()
                .iter()
                .all(|v| v.frame().origin.y >= 0.)
        );
        if name.len() > 100 && size.height == 540. {
            assert!(scroll.hasVerticalScroller());
            assert!(scroll.documentVisibleRect().origin.y > 0.);
        } else {
            assert!(!scroll.hasVerticalScroller());
        }
    }
    lib.entries[index].path = original;
    lib.render(d);
}

#[cfg(test)]
pub(super) fn check_paging(d: &Delegate) {
    let w = d.ivars().window.get().unwrap();
    // A first selection must not change the width or position of any card.
    for size in [
        NSSize::new(1469., 813.),
        NSSize::new(1920., 964.),
        NSSize::new(960., 540.),
    ] {
        w.setContentSize(size);
        d.show_library();
        let current_scroll = || {
            let state = d.ivars().library.borrow();
            state.as_ref().unwrap().scroll.clone().unwrap()
        };
        if size.width == 1469. {
            // Simulate an initial grid measured before the 17-point scroller gutter.
            let grid = current_scroll().documentView().unwrap();
            let mut stale = grid.frame().size;
            stale.width += 17.;
            grid.setFrameSize(stale);
            w.update();
        }
        let layout = || {
            w.display();
            let scroll = current_scroll();
            let grid = scroll.documentView().unwrap();
            let frames: Vec<_> = grid
                .subviews()
                .to_vec()
                .into_iter()
                .filter(|v| v.tag() > 0)
                .map(|v| (v.tag(), v.frame()))
                .collect();
            (grid.bounds().size, scroll.contentSize(), frames)
        };
        let (grid, viewport, frames) = layout();
        assert_eq!(frames.len(), LIMIT + 1);
        let id = frames[1].0;
        let cover = w
            .contentView()
            .unwrap()
            .viewWithTag(id)
            .unwrap()
            .downcast::<NSButton>()
            .unwrap();
        // SAFETY: Exercise the cover's installed action while its delegate is alive.
        unsafe { cover.performClick(None) };
        assert_eq!(
            d.ivars().library.borrow().as_ref().unwrap().selected,
            Some(id as i64)
        );
        let (after, visible, selected_frames) = layout();
        assert_eq!(grid.width, viewport.width);
        assert_eq!(after.width, visible.width);
        assert_eq!(grid, after);
        assert_eq!(frames, selected_frames);
        {
            let cards = current_scroll().documentView().unwrap().subviews().to_vec();
            let outlined: Vec<_> = cards
                .iter()
                .filter_map(|view| view.downcast_ref::<NSBox>())
                .filter(|panel| panel.borderWidth() > 0.)
                .collect();
            assert_eq!(outlined.len(), 1);
            assert_eq!(outlined[0].frame().mid().x, cover.frame().mid().x);
            assert!((outlined[0].frame().mid().y - cover.frame().mid().y).abs() < 2.);
        }
        check_inspector(d, id, size);

        // Test the Library grid without the separate Home feature.
        d.handle_library_action(SHELF - 1, None);
        let search = d.ivars().library.borrow().as_ref().unwrap().search.clone();
        let root = w.contentView().unwrap();
        search.setStringValue(ns_string!("Unavailable item"));
        d.handle_library_action(SEARCH, None);
        let (grid, viewport, cards) = layout();
        assert_eq!(cards.len(), 24);
        assert_eq!(grid.height > viewport.height, size.width < 1920.);
        assert!(root.viewWithTag(PREV).is_none() && root.viewWithTag(NEXT).is_none());

        search.setStringValue(ns_string!("Unavailable"));
        d.handle_library_action(SEARCH, None);
        let first = layout().2;
        assert_eq!(first.len(), 24);
        assert!(root.viewWithTag(NEXT).is_some());
        d.handle_library_action(NEXT, None);
        let last = layout().2;
        assert_eq!(last.len(), 1);
        assert!(!first.iter().any(|card| card.0 == last[0].0));
        d.handle_library_action(PREV, None);
        assert_eq!(layout().2, first);
        d.handle_library_action(SHELF, None);
    }
    let root = w.contentView().unwrap();
    for (width, height) in [(560., 360.), (960., 540.)] {
        w.setContentSize(NSSize::new(width, height));
        let control = |tag| {
            root.viewWithTag(tag)
                .unwrap()
                .downcast::<NSButton>()
                .unwrap()
        };
        let clear = control(CLEAR);
        assert!(clear.isEnabled() && clear.hasDestructiveAction());
        if width >= 800. {
            assert!(
                clear.frame().origin.y + clear.frame().size.height
                    < control(SHELF - 4).frame().origin.y
            );
        } else {
            assert_eq!(clear.imagePosition(), NSCellImagePosition::ImageOnly);
            assert!(
                clear.frame().origin.x
                    >= control(SHELF - 4).frame().origin.x + control(SHELF - 4).frame().size.width
            );
        }
        let open = control(OPEN);
        let add = control(ADD);
        assert_eq!(
            control(REVEAL).title().to_string(),
            if width >= 960. {
                "Reveal in Finder"
            } else {
                "Reveal"
            }
        );
        assert_eq!(open.action(), Some(sel!(chooseDocument:)));
        assert_eq!(add.action(), Some(sel!(addToLibrary:)));
        assert!(open.frame().origin.x + open.frame().size.width < add.frame().origin.x);
        let search = d.ivars().library.borrow().as_ref().unwrap().search.frame();
        assert!(
            search.size.width >= 150.
                && search.origin.x + search.size.width < open.frame().origin.x
        );
        for b in [
            open,
            add,
            control(READ),
            control(FAVORITE),
            control(HIDE),
            control(REVEAL),
            control(REMOVE),
            clear,
            control(PREV),
            control(NEXT),
        ] {
            assert!(!b.isBordered());
            assert!(b.image().is_some());
            assert!(b.imageHugsTitle());
            assert_eq!(b.alignment(), NSTextAlignment::Center);
        }
        let selected = d
            .ivars()
            .library
            .borrow()
            .as_ref()
            .unwrap()
            .selected
            .unwrap();
        let entries = d.ivars().storage.entries().unwrap();
        let other = entries
            .iter()
            .find(|e| e.id != selected && !e.path.is_file())
            .unwrap();
        let menu = root.viewWithTag(other.id as isize).unwrap().menu().unwrap();
        assert!(!menu.itemWithTag(READ).unwrap().isEnabled());
        assert!(!menu.itemWithTag(REVEAL).unwrap().isEnabled());
        assert!(menu.itemWithTag(REMOVE).unwrap().isEnabled());
        menu.performActionForItemAtIndex(menu.indexOfItemWithTag(FAVORITE));
        let updated = d.ivars().storage.entries().unwrap();
        assert!(
            updated
                .iter()
                .any(|e| e.id == other.id && e.favorite != other.favorite)
        );
        assert_eq!(
            d.ivars().library.borrow().as_ref().unwrap().selected,
            Some(selected)
        );
        let next = root
            .viewWithTag(NEXT)
            .unwrap()
            .downcast::<NSButton>()
            .unwrap();
        unsafe {
            next.performClick(None);
        }
        assert_eq!(d.ivars().library.borrow().as_ref().unwrap().offset, LIMIT);
        let prev = root
            .viewWithTag(PREV)
            .unwrap()
            .downcast::<NSButton>()
            .unwrap();
        unsafe {
            prev.performClick(None);
        }
        assert_eq!(d.ivars().library.borrow().as_ref().unwrap().offset, 0);
    }
}

#[cfg(test)]
pub(super) fn check_import(d: &Delegate, sample: &NSURL) {
    let window = d.ivars().window.get().unwrap();
    let add = window
        .contentView()
        .unwrap()
        .viewWithTag(ADD)
        .unwrap()
        .downcast::<NSButton>()
        .unwrap();
    assert_eq!(add.title().to_string(), "Add to Library");
    assert!(add.image().is_some());
    assert!(d.add_panel().allowsMultipleSelection());
    assert!(!d.open_panel().allowsMultipleSelection());
    let dir = tempfile::tempdir().unwrap();
    let first = dir.path().join("One.pdf");
    let second = dir.path().join("İkinci kitap.pdf");
    let invalid = dir.path().join("Invalid.pdf");
    for path in [&first, &second] {
        std::fs::copy(sample.to_file_path().unwrap(), path).unwrap();
    }
    std::fs::write(&invalid, b"not a PDF").unwrap();
    let urls = [&first, &second, &invalid].map(|p| NSURL::from_file_path(p).unwrap());
    let storage = &d.ivars().storage;
    let previous = storage.last_directory().unwrap();
    progress::check(d, &urls);
    let (added, failed) = d
        .add_documents(&NSArray::from_retained_slice(&urls))
        .unwrap();
    assert!(
        NSApplication::sharedApplication(d.mtm())
            .modalWindow()
            .is_none()
    );
    assert_eq!(added, 2);
    assert_eq!(failed.len(), 1);
    assert!(failed[0].contains("Invalid.pdf"));
    assert!(d.ivars().reader.borrow().is_none());
    assert_eq!(storage.last_directory().unwrap(), previous);
    let entries = storage.entries().unwrap();
    let unread: Vec<_> = entries.iter().filter(|e| e.last_opened.is_none()).collect();
    assert_eq!(unread.len(), 2);
    assert!(unread.iter().all(|e| e.pages == 3 && !e.started()));
    let selected = d
        .ivars()
        .library
        .borrow()
        .as_ref()
        .unwrap()
        .selected
        .unwrap();
    assert!(unread.iter().any(|e| e.id == selected && e.path == second));
    assert_eq!(
        d.add_documents(&NSArray::from_slice(&[&*urls[0]]))
            .unwrap()
            .0,
        0
    );
    let read = window
        .contentView()
        .unwrap()
        .viewWithTag(READ)
        .unwrap()
        .downcast::<NSButton>()
        .unwrap();
    unsafe {
        read.performClick(None);
    }
    assert_eq!(window.title().to_string(), "İkinci kitap.pdf");
    let reader = d.ivars().reader.borrow().clone().unwrap();
    reader.check_reset(1);
    reader.check_home();
    assert!(
        storage
            .entries()
            .unwrap()
            .iter()
            .any(|e| e.id == selected && e.last_opened.is_some())
    );
}

#[cfg(test)]
pub(super) fn check_clear(d: &Delegate, sample: &NSURL) {
    let store = &d.ivars().storage;
    let entries = store.entries().unwrap();
    assert!(entries.len() > LIMIT);
    let path = sample.to_file_path().unwrap();
    let original = std::fs::read(&path).unwrap();
    let previous = store.last_directory().unwrap();
    let entry = entries.iter().find(|e| e.path == path).unwrap();
    store.save_flags(entry.id, true, true).unwrap();
    d.show_library();
    let window = d.ivars().window.get().unwrap();
    let clear = || {
        window
            .contentView()
            .unwrap()
            .viewWithTag(CLEAR)
            .unwrap()
            .downcast::<NSButton>()
            .unwrap()
    };
    let search = d.ivars().library.borrow().as_ref().unwrap().search.clone();
    search.setStringValue(ns_string!("no matching book"));
    d.handle_library_action(SEARCH, None);
    assert!(clear().isEnabled());
    answer_removal(d, NSAlertFirstButtonReturn);
    unsafe {
        clear().performClick(None);
    }
    assert_eq!(store.entries().unwrap().len(), entries.len());
    assert_eq!(search.stringValue().to_string(), "no matching book");
    answer_removal(d, NSAlertSecondButtonReturn);
    unsafe {
        clear().performClick(None);
    }
    assert!(store.entries().unwrap().is_empty());
    assert!(!clear().isEnabled());
    assert_eq!(store.last_directory().unwrap(), previous);
    assert_eq!(std::fs::read(&path).unwrap(), original);
}
