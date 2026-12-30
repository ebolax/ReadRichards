//! Shared AppKit viewport for DjVu, comics, ebooks and TextKit pages.
mod archive;
mod djvu;
mod ebook;
mod epub;
mod fb2;
mod mobi;
mod selection;
mod text;
use super::{
    DocumentReader, Reader, ReaderCapabilities,
    layout::{Layout, Wide},
};
use crate::window::rect;
use archive::Book;
use objc2::{
    AnyThread, DefinedClass, MainThreadOnly, define_class, msg_send,
    rc::{Retained, Weak},
    sel,
};
use objc2_app_kit::{
    NSAffineTransformNSAppKitAdditions, NSCompositingOperation, NSEvent, NSEventPhase,
    NSGraphicsContext, NSImage, NSScrollView, NSView, NSViewBoundsDidChangeNotification,
};
use objc2_foundation::{
    MainThreadMarker, NSAffineTransform, NSNotification, NSNotificationCenter, NSPoint, NSRect,
    NSSize,
};
use std::{
    cell::{Cell, RefCell},
    path::Path,
};
use text::TextDocument;

fn is_ebook(format: &str) -> bool {
    matches!(format, "epub" | "mobi" | "azw3" | "fb2")
}

fn is_text(format: &str) -> bool {
    matches!(format, "doc" | "docx" | "odt" | "rtf" | "txt")
}

pub(super) fn count(path: &Path, format: &str) -> Result<usize, &'static str> {
    if is_ebook(format) {
        return Ok(ebook::Ebook::open(path, format)?.count());
    }
    if is_text(format) {
        return Ok(TextDocument::open(path, format)?.count());
    }
    if format == "djvu" {
        return djvu::count(path);
    }
    archive::count(path, format)
}

enum Content {
    Comic(Book),
    Djvu(Box<djvu::Book>),
    Text(TextDocument),
    Ebook(Box<ebook::Ebook>),
}

impl Content {
    fn index(&self) -> Option<&selection::Selection> {
        match self {
            Self::Ebook(book) => Some(&book.index),
            Self::Djvu(book) if !book.index.text.is_empty() => Some(&book.index),
            _ => None,
        }
    }
    fn image(&self, i: usize) -> Option<Retained<NSImage>> {
        match self {
            Self::Comic(book) => book.image(i),
            Self::Djvu(book) => book.image(i),
            _ => None,
        }
    }

    fn size(&self, index: usize) -> NSSize {
        match self {
            Self::Comic(book) => book.pages[index].size,
            Self::Djvu(book) => book.size(index),
            Self::Text(_) => text::PAPER,
            Self::Ebook(_) => ebook::PAPER,
        }
    }
}

pub(super) fn cover(path: &Path, format: &str) -> Option<Retained<NSImage>> {
    if is_ebook(format) {
        let embedded = match format {
            "mobi" | "azw3" => mobi::cover(path, format),
            "fb2" => fb2::cover(path),
            _ => None,
        };
        if let Some(image) = embedded {
            return Some(thumbnail(image));
        }
        return Some(ebook::Ebook::open(path, format).ok()?.cover());
    }
    if is_text(format) {
        return Some(TextDocument::open(path, format).ok()?.cover());
    }
    if format == "djvu" {
        return djvu::cover(path);
    }
    Some(thumbnail(archive::first_image(path, format)?))
}

fn thumbnail(image: Retained<NSImage>) -> Retained<NSImage> {
    let size = image.size();
    let scale = (240. / size.width).min(320. / size.height);
    let thumb = NSImage::initWithSize(
        NSImage::alloc(),
        NSSize::new((size.width * scale).ceil(), (size.height * scale).ceil()),
    );
    #[allow(deprecated)]
    {
        thumb.lockFocus();
        image.drawInRect(NSRect::new(NSPoint::ZERO, thumb.size()));
        thumb.unlockFocus();
    }
    thumb
}

#[derive(Clone, Copy)]
struct Sheet {
    index: usize,
    frame: NSRect,
    rotate: bool,
}

struct CanvasState {
    content: Content,
    sheets: RefCell<Vec<Sheet>>,
    images: RefCell<Vec<(usize, Retained<NSImage>)>>,
    page: Cell<usize>,
    controller: RefCell<Option<Weak<Reader>>>,
    layout: Cell<Option<Layout>>,
    updating: Cell<bool>,
}

define_class!(
    // SAFETY: This NSView and all its notifications live on the AppKit thread.
    #[unsafe(super = NSView)]
    #[name = "ReadRichardsPageCanvas"]
    #[thread_kind = MainThreadOnly]
    #[ivars = CanvasState]
    struct Canvas;

    impl Canvas {
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_focus(&self) -> bool { true }

        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool { true }

        #[unsafe(method(drawRect:))]
        fn draw(&self, dirty: NSRect) {
            self.draw_pages(dirty);
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            if !self.select_text(event, true) {
                // SAFETY: Forward other backends to the standard NSView responder.
                unsafe { let _: () = msg_send![super(self), mouseDown: event]; }
            }
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            if !self.select_text(event, false) {
                // SAFETY: Forward other backends to the standard NSView responder.
                unsafe { let _: () = msg_send![super(self), mouseDragged: event]; }
            }
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            if let Some(book) = self.ivars().content.index() {
                book.end_drag();
            } else {
                // SAFETY: Forward other backends to the standard NSView responder.
                unsafe { let _: () = msg_send![super(self), mouseUp: event]; }
            }
        }

        #[unsafe(method(validateMenuItem:))]
        fn validate_menu_item(&self, item: &objc2_app_kit::NSMenuItem) -> bool {
            if item.action() == Some(sel!(copy:)) {
                self.ivars().content.index().is_some_and(selection::Selection::has_selection)
            } else if item.action() == Some(sel!(selectAll:)) {
                self.ivars().content.index().is_some()
            } else {
                true
            }
        }

        #[unsafe(method(selectAll:))]
        fn select_all(&self, _: Option<&objc2::runtime::AnyObject>) {
            if let Some(book) = self.ivars().content.index() {
                book.select_page(self.ivars().page.get() - 1);
                self.setNeedsDisplay(true);
            }
        }

        #[unsafe(method(copy:))]
        fn copy_selection(&self, _: Option<&objc2::runtime::AnyObject>) {
            self.copy_to(&objc2_app_kit::NSPasteboard::generalPasteboard());
        }

        #[unsafe(method(pagesScrolled:))]
        fn scrolled(&self, _: &NSNotification) {
            self.update_progress();
        }
    }
);

impl Canvas {
    fn copy_to(&self, board: &objc2_app_kit::NSPasteboard) {
        if let Some(book) = self.ivars().content.index()
            && let Some(text) = book.selected_text()
        {
            board.clearContents();
            // SAFETY: Write a plain string using AppKit's standard string type.
            board.setString_forType(&objc2_foundation::NSString::from_str(&text), unsafe {
                objc2_app_kit::NSPasteboardTypeString
            });
        }
    }

    fn select_text(&self, event: &NSEvent, begin: bool) -> bool {
        let content = &self.ivars().content;
        let Some(book) = content.index() else {
            return false;
        };
        if begin && let Some(window) = self.window() {
            window.makeFirstResponder(Some(self));
        }
        if !begin {
            self.autoscroll(event);
        }
        let p = self.convertPoint_fromView(event.locationInWindow(), None);
        for sheet in self.ivars().sheets.borrow().iter() {
            let r = sheet.frame;
            if self.mouse_inRect(p, r) {
                let x = (p.x - r.origin.x) / r.size.width;
                let y = (p.y - r.origin.y) / r.size.height;
                let (x, y) = if sheet.rotate { (y, 1. - x) } else { (x, y) };
                let size = content.size(sheet.index);
                let point = NSPoint::new(x * size.width, y * size.height);
                let pos = match content {
                    Content::Ebook(b) => b.caret(sheet.index, point),
                    Content::Djvu(b) => b.caret(sheet.index, point),
                    _ => return false,
                };
                book.drag(pos, begin);
                self.setNeedsDisplay(true);
                break;
            }
        }
        true
    }

    fn reveal_selection(&self, index: usize) {
        let sheet = self
            .ivars()
            .sheets
            .borrow()
            .iter()
            .find(|s| s.index == index)
            .copied();
        if let Some(sheet) = sheet
            && let Some(target) = match &self.ivars().content {
                Content::Ebook(book) => book.selection_rect(index, sheet.frame),
                Content::Djvu(book) => book.highlights(sheet, false),
                _ => None,
            }
        {
            self.scrollRectToVisible(target);
        }
        self.setNeedsDisplay(true);
    }

    fn draw_pages(&self, dirty: NSRect) {
        let s = self.ivars();
        for sheet in s.sheets.borrow().iter() {
            let r = sheet.frame;
            if r.origin.x + r.size.width <= dirty.origin.x
                || r.origin.x >= dirty.origin.x + dirty.size.width
                || r.origin.y + r.size.height <= dirty.origin.y
                || r.origin.y >= dirty.origin.y + dirty.size.height
            {
                continue;
            }
            if let Content::Ebook(book) = &s.content {
                book.draw(
                    sheet.index,
                    r,
                    self.window().map_or(1., |w| w.backingScaleFactor()),
                );
                continue;
            }
            if matches!(s.content, Content::Text(_)) {
                objc2_app_kit::NSColor::whiteColor().setFill();
                objc2_app_kit::NSBezierPath::fillRect(r);
                continue;
            };
            let mut images = s.images.borrow_mut();
            let image = if let Some(i) = images.iter().position(|(n, _)| *n == sheet.index) {
                images.remove(i).1
            } else if let Some(img) = s.content.image(sheet.index) {
                img
            } else {
                continue;
            };
            images.insert(0, (sheet.index, image.clone()));
            images.truncate(3);
            drop(images);
            NSGraphicsContext::saveGraphicsState_class();
            let dst = if sheet.rotate {
                let transform = NSAffineTransform::transform();
                transform.translateXBy_yBy(r.origin.x + r.size.width, r.origin.y);
                transform.rotateByDegrees(90.);
                transform.concat();
                rect(0., 0., r.size.height, r.size.width)
            } else {
                r
            };
            // SAFETY: The source is the entire image and no drawing hints are supplied.
            unsafe {
                image.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
                    dst,
                    NSRect::ZERO,
                    NSCompositingOperation::SourceOver,
                    1.,
                    true,
                    None,
                );
            }
            NSGraphicsContext::restoreGraphicsState_class();
            if let Content::Djvu(book) = &s.content {
                book.highlights(*sheet, true);
            }
        }
    }

    fn update_progress(&self) {
        let s = self.ivars();
        let Some(layout) = s.layout.get().filter(|l| l.continuous()) else {
            return;
        };
        if s.updating.get() {
            return;
        }
        let visible = self.visibleRect();
        let sheets = s.sheets.borrow();
        let i = if layout.horizontal() {
            let middle = visible.origin.x + visible.size.width / 2.;
            if visible.origin.x <= 0.5 {
                0
            } else if visible.origin.x + visible.size.width >= self.bounds().size.width - 0.5 {
                sheets.len() - 1
            } else {
                sheets.partition_point(|sheet| {
                    sheet.frame.origin.x + sheet.frame.size.width + layout.gap() / 2. < middle
                })
            }
        } else {
            let middle = visible.origin.y + visible.size.height / 2.;
            sheets.partition_point(|sheet| sheet.frame.origin.y + sheet.frame.size.height < middle)
        };
        let page = sheets[i.min(sheets.len() - 1)].index + 1;
        drop(sheets);
        if s.page.replace(page) != page
            && let Some(reader) = s.controller.borrow().as_ref().and_then(Weak::load)
        {
            reader.native_page_changed();
        }
    }
}

pub(super) struct Paged {
    scroll: Retained<NSScrollView>,
    canvas: Retained<Canvas>,
    turned_in_gesture: Cell<bool>,
}

impl Paged {
    fn text(&self) -> Option<&TextDocument> {
        match &self.canvas.ivars().content {
            Content::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn open(
        mtm: MainThreadMarker,
        path: &Path,
        format: &str,
        area: NSRect,
    ) -> Result<Self, &'static str> {
        let content = if is_ebook(format) {
            Content::Ebook(Box::new(ebook::Ebook::open(path, format)?))
        } else if is_text(format) {
            Content::Text(TextDocument::open(path, format)?)
        } else if format == "djvu" {
            Content::Djvu(Box::new(djvu::Book::open(path)?))
        } else {
            Content::Comic(Book::open(path, format)?)
        };
        let mut images = Vec::new();
        if let Content::Djvu(book) = &content {
            images.push((
                0,
                book.image(0).ok_or_else(|| crate::i18n::t("error.djvu"))?,
            ));
        }
        let scroll = NSScrollView::initWithFrame(NSScrollView::alloc(mtm), area);
        scroll.setHasVerticalScroller(true);
        scroll.setHasHorizontalScroller(true);
        scroll.setAutohidesScrollers(true);
        let canvas = Canvas::alloc(mtm).set_ivars(CanvasState {
            content,
            sheets: RefCell::default(),
            images: RefCell::new(images),
            page: Cell::new(1),
            controller: RefCell::default(),
            layout: Cell::default(),
            updating: Cell::default(),
        });
        // SAFETY: Initialize the NSView subclass using its designated initializer.
        let canvas: Retained<Canvas> =
            unsafe { msg_send![super(canvas),initWithFrame: NSRect::new(NSPoint::ZERO,area.size)] };
        scroll.setDocumentView(Some(&canvas));
        Ok(Self {
            scroll,
            canvas,
            turned_in_gesture: Cell::default(),
        })
    }

    fn scroll_to(&self, x: f64, y: f64) {
        let clip = self.scroll.contentView();
        let bounds = NSRect::new(NSPoint::new(x, y), clip.bounds().size);
        clip.scrollToPoint(clip.constrainBoundsRect(bounds).origin);
        self.scroll.reflectScrolledClipView(&clip);
    }

    fn arrange(&self, l: Layout, anchor: Option<NSPoint>) {
        let s = self.canvas.ivars();
        s.updating.set(true);
        s.layout.set(Some(l));
        s.page.set(l.page);
        self.place_sheets(l, anchor, self.scroll.bounds().size);
        s.updating.set(false);
    }

    fn place_sheets(&self, l: Layout, anchor: Option<NSPoint>, viewport: NSSize) {
        let s = self.canvas.ivars();
        let gap = l.gap();
        let start = if l.continuous() { 0 } else { l.page - 1 };
        let end = if l.continuous() {
            self.page_count()
        } else {
            l.page + usize::from(l.pair)
        };
        let mut sheets: Vec<_> = (start..end)
            .map(|index| {
                let mut size = s.content.size(index);
                let rotate = l.prefs.wide == Wide::Rotate && self.wide(index + 1);
                if rotate {
                    std::mem::swap(&mut size.width, &mut size.height);
                }
                Sheet {
                    index,
                    frame: NSRect::new(NSPoint::ZERO, size),
                    rotate,
                }
            })
            .collect();
        let mut target = l.page - 1 - start;
        let row = l.pair || l.horizontal();
        if row && l.rtl {
            sheets.reverse();
            target = sheets.len() - 1 - target;
        }
        if l.pair {
            let a = sheets[0].frame.size;
            let b = sheets[1].frame.size;
            let scale = l.scale(
                NSSize::new((viewport.width - gap).max(1.), viewport.height),
                NSSize::new(a.width + b.width, a.height.max(b.height)),
            );
            for sheet in &mut sheets {
                sheet.frame.size.width = (sheet.frame.size.width * scale).floor().max(1.);
                sheet.frame.size.height = (sheet.frame.size.height * scale).floor().max(1.);
            }
        } else {
            for sheet in &mut sheets {
                let size = sheet.frame.size;
                let scale = l.scale(viewport, size);
                sheet.frame.size = NSSize::new(
                    (size.width * scale).floor().max(1.),
                    (size.height * scale).floor().max(1.),
                );
            }
        }
        let mut width = 0_f64;
        let mut height = 0_f64;
        for sheet in &sheets {
            let size = sheet.frame.size;
            if row {
                width += size.width;
                height = height.max(size.height);
            } else {
                width = width.max(size.width);
                height += size.height;
            }
        }
        if row {
            width += gap * (sheets.len() - 1) as f64;
        } else {
            height += gap * (sheets.len() - 1) as f64;
        }
        let bounds = NSSize::new(width.max(viewport.width), height.max(viewport.height));
        // Non-overlay horizontal scrollers reserve part of the page height.
        // Measure only after determining whether this row actually overflows.
        if l.horizontal()
            && width > viewport.width
            && viewport.height == self.scroll.bounds().size.height
        {
            self.canvas.setFrameSize(bounds);
            self.scroll.tile();
            let height = self.scroll.contentSize().height;
            if height < viewport.height {
                return self.place_sheets(l, anchor, NSSize::new(viewport.width, height));
            }
        }
        let mut x = (bounds.width - width) / 2.;
        let mut y = (bounds.height - height) / 2.;
        for sheet in &mut sheets {
            let size = sheet.frame.size;
            sheet.frame.origin = if row {
                let p = NSPoint::new(x, (bounds.height - size.height) / 2.);
                x += size.width + gap;
                p
            } else {
                let p = NSPoint::new((bounds.width - size.width) / 2., y);
                y += size.height + gap;
                p
            };
        }
        let r = sheets[target].frame;
        let (cx, cy) = l.center();
        let mut dest = NSPoint::new(bounds.width * cx - viewport.width / 2., r.origin.y);
        if l.horizontal() {
            dest.x = r.origin.x + (r.size.width - viewport.width) / 2.;
        }
        if l.steps > 1 {
            dest.x = r.origin.x + r.size.width * cx - viewport.width / 2.;
            dest.y += r.size.height * cy - viewport.height / 2.;
        }
        if let Some(point) = anchor {
            let p = self.canvas.convertPoint_fromView(point, Some(&self.scroll));
            let old = s.sheets.borrow();
            if let Some(sheet) = old.iter().find(|sheet| {
                p.y >= sheet.frame.origin.y
                    && p.y <= sheet.frame.origin.y + sheet.frame.size.height
                    && p.x >= sheet.frame.origin.x
                    && p.x <= sheet.frame.origin.x + sheet.frame.size.width
            }) && let Some(new) = sheets.iter().find(|new| new.index == sheet.index)
            {
                let a = sheet.frame;
                let b = new.frame;
                let origin = self.canvas.visibleRect().origin;
                dest.x =
                    origin.x + b.origin.x + (p.x - a.origin.x) * b.size.width / a.size.width - p.x;
                dest.y = origin.y + b.origin.y + (p.y - a.origin.y) * b.size.height / a.size.height
                    - p.y;
            }
        }
        if let Content::Text(text) = &s.content {
            text.hide_pages();
            for sheet in &sheets {
                text.place(&self.canvas, sheet.index, sheet.frame);
            }
        }
        s.sheets.replace(sheets);
        self.canvas.setFrameSize(bounds);
        self.canvas.setNeedsDisplay(true);
        self.scroll_to(dest.x, dest.y);
    }
}

impl DocumentReader for Paged {
    fn capabilities(&self) -> ReaderCapabilities {
        let text = self.text().is_some() || self.canvas.ivars().content.index().is_some();
        ReaderCapabilities {
            search: text,
            selection: text,
        }
    }
    fn search(&self, query: &str) {
        if let Some(book) = self.canvas.ivars().content.index() {
            book.search(query);
            self.canvas.setNeedsDisplay(true);
        } else if let Some(text) = self.text() {
            text.search(query);
        }
    }
    fn match_count(&self) -> usize {
        if let Some(book) = self.canvas.ivars().content.index() {
            return book.match_count();
        }
        self.text().map_or(0, TextDocument::match_count)
    }
    fn show_match(&self, index: usize) {
        let s = self.canvas.ivars();
        let Some(reader) = s.controller.borrow().as_ref().and_then(Weak::load) else {
            return;
        };
        let focus_result = reader.ivars().controls.search.currentEditor().is_none();
        match &s.content {
            Content::Text(text) => {
                if let Some((page, range)) = text.hit(index) {
                    reader.render(page + 1);
                    text.select(page, range, focus_result);
                }
            }
            _ => {
                if let Some(page) = s.content.index().and_then(|book| book.select_match(index)) {
                    reader.render(page + 1);
                    self.canvas.reveal_selection(page);
                    if focus_result {
                        reader.focus_document();
                    }
                }
            }
        }
    }
    fn select_page_text(&self) -> bool {
        if let Some(book) = self.canvas.ivars().content.index() {
            let selected = book.select_page(self.page() - 1);
            self.canvas.setNeedsDisplay(true);
            return selected;
        }
        self.text()
            .is_some_and(|text| text.select_page(self.page() - 1))
    }
    fn selected_text(&self) -> Option<String> {
        if let Some(book) = self.canvas.ivars().content.index() {
            return book.selected_text();
        }
        self.text()?.selected_text()
    }

    fn view(&self) -> &NSView {
        &self.scroll
    }
    fn focus_view(&self) -> &NSView {
        &self.canvas
    }
    fn page_count(&self) -> usize {
        match &self.canvas.ivars().content {
            Content::Comic(book) => book.pages.len(),
            Content::Djvu(book) => book.count(),
            Content::Text(text) => text.count(),
            Content::Ebook(book) => book.count(),
        }
    }
    fn page(&self) -> usize {
        self.canvas.ivars().page.get()
    }
    fn wide(&self, page: usize) -> bool {
        let size = self.canvas.ivars().content.size(page - 1);
        size.width > 1.15 * size.height
    }
    fn layout(&self, l: Layout) {
        self.arrange(l, None);
    }
    fn scroll_wheel(&self, event: &NSEvent) -> bool {
        let state = self.canvas.ivars();
        if state.layout.get().is_none_or(Layout::continuous) {
            return false;
        }
        let phase = event.phase();
        if phase.intersects(NSEventPhase::Began | NSEventPhase::MayBegin)
            || (phase.is_empty() && event.momentumPhase().is_empty())
        {
            self.turned_in_gesture.set(false);
        }
        // Let AppKit finish any native scrolling that preceded the turn.
        if phase.intersects(NSEventPhase::Ended | NSEventPhase::Cancelled) {
            return false;
        }
        // A single trackpad swipe must not flip through several fitted pages.
        if self.turned_in_gesture.get() {
            return true;
        }
        let dy = event.scrollingDeltaY();
        if dy.abs() <= event.scrollingDeltaX().abs() || !event.momentumPhase().is_empty() {
            return false;
        }
        let forward = dy < 0.;
        let visible = self.canvas.visibleRect();
        let remaining = if forward {
            self.canvas.bounds().size.height - visible.origin.y - visible.size.height
        } else {
            visible.origin.y
        };
        if remaining > 0.5 {
            // Keep smooth scrolling native. Clamp discrete wheel movement so
            // reaching the edge and turning a page are separate wheel ticks.
            if event.hasPreciseScrollingDeltas() {
                return false;
            }
            self.scroll_to(
                visible.origin.x,
                visible.origin.y - dy * self.scroll.verticalLineScroll(),
            );
            return true;
        }
        let Some(reader) = state.controller.borrow().as_ref().and_then(Weak::load) else {
            return false;
        };
        let page = self.page();
        reader.turn(forward);
        self.turned_in_gesture.set(!phase.is_empty());
        // Enter a tall previous page at its bottom. Split steps
        // already position their own region during layout.
        if !forward && self.page() != page && state.layout.get().is_some_and(|l| l.steps == 1) {
            self.scroll_to(
                self.canvas.visibleRect().origin.x,
                self.canvas.bounds().size.height,
            );
        }
        true
    }

    fn pan(&self, from: NSPoint, to: NSPoint) {
        let a = self.canvas.convertPoint_fromView(from, None);
        let b = self.canvas.convertPoint_fromView(to, None);
        let p = self.canvas.visibleRect().origin;
        self.scroll_to(p.x + a.x - b.x, p.y + a.y - b.y);
    }
    fn zoom_at(&self, point: NSPoint, ratio: f64) -> bool {
        let Some(mut l) = self.canvas.ivars().layout.get() else {
            return false;
        };
        l.page = self.page();
        l.prefs.zoom = (f64::from(l.prefs.zoom) * ratio).round() as u16;
        self.arrange(l, Some(point));
        true
    }
    fn attach(&self, controller: &Retained<Reader>) {
        self.canvas
            .ivars()
            .controller
            .replace(Some(Weak::from_retained(controller)));
        let clip = self.scroll.contentView();
        clip.setPostsBoundsChangedNotifications(true);
        // SAFETY: The canvas accepts bounds notifications from this clip view until detach.
        unsafe {
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                &self.canvas,
                sel!(pagesScrolled:),
                Some(NSViewBoundsDidChangeNotification),
                Some(&clip),
            );
        }
    }
    fn detach(&self) {
        self.canvas.ivars().controller.take();
        // SAFETY: Remove the exact registration made in attach.
        unsafe {
            NSNotificationCenter::defaultCenter().removeObserver_name_object(
                &self.canvas,
                Some(NSViewBoundsDidChangeNotification),
                Some(&self.scroll.contentView()),
            );
        }
    }
}

#[cfg(test)]
pub(super) fn check_archive(mtm: MainThreadMarker) {
    use crate::reader::layout::{Mode, Preferences};
    use objc2_app_kit::{NSBezierPath, NSColor};
    use std::{fs, process::Command};

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("part")).unwrap();
    fs::create_dir(root.join("__MACOSX")).unwrap();
    for (name, w, h) in [("part/10.tif", 24., 48.), ("part/2.TIFF", 64., 32.)] {
        let img = NSImage::initWithSize(NSImage::alloc(), NSSize::new(w, h));
        #[allow(deprecated)]
        {
            img.lockFocus();
            NSColor::redColor().setFill();
            NSBezierPath::fillRect(rect(0., 0., w, h));
            img.unlockFocus();
        }
        fs::write(root.join(name), img.TIFFRepresentation().unwrap().to_vec()).unwrap();
    }
    for name in ["part/._1.jpg", "__MACOSX/0.jpg", "ComicInfo.xml", "bad.jpg"] {
        fs::write(root.join(name), b"metadata").unwrap();
    }
    ebook::check_layout();
    epub::check_book(root);
    fb2::check_book(root);
    mobi::check_book(root);
    let zip = |name: &str, files: &[&str]| {
        assert!(
            Command::new("/usr/bin/zip")
                .current_dir(root)
                .args(["-q", name])
                .args(files)
                .status()
                .unwrap()
                .success()
        );
        root.join(name)
    };
    let path = zip(
        "order.cbz",
        &[
            "part/10.tif",
            "part/._1.jpg",
            "__MACOSX/0.jpg",
            "ComicInfo.xml",
            "part/2.TIFF",
        ],
    );
    assert_eq!(count(&path, "cbz"), Ok(2));
    assert!(count(&path, "cb7").is_err());
    assert!(count(&zip("empty.cbz", &["ComicInfo.xml"]), "cbz").is_err());
    assert!(count(&zip("broken.cbz", &["bad.jpg"]), "cbz").is_err());
    let first = cover(&path, "cbz").unwrap().size();
    assert!(first.width > first.height);
    let comic = Paged::open(mtm, &path, "cbz", rect(0., 0., 400., 300.)).unwrap();
    assert!(comic.wide(1) && !comic.wide(2));
    let mut l = Layout {
        prefs: Preferences {
            mode: Mode::Single,
            wide: Wide::Rotate,
            ..Default::default()
        },
        rtl: false,
        page: 1,
        pair: false,
        step: 0,
        steps: 1,
        rotate: true,
    };
    comic.layout(l);
    let state = comic.canvas.ivars();
    let rotated = state.sheets.borrow()[0].frame.size;
    assert!(rotated.height > rotated.width);
    l.prefs.wide = Wide::Split;
    l.rotate = false;
    l.steps = 2;
    comic.layout(l);
    let left = comic.canvas.visibleRect().origin.x;
    l.step = 1;
    comic.layout(l);
    assert!(comic.canvas.visibleRect().origin.x > left);
    l.prefs.mode = Mode::Continuous;
    l.prefs.spacing = false;
    l.prefs.wide = Wide::Keep;
    l.steps = 1;
    l.step = 0;
    comic.layout(l);
    let frames = state.sheets.borrow();
    assert_eq!(
        frames[0].frame.origin.y + frames[0].frame.size.height,
        frames[1].frame.origin.y
    );
    drop(frames);
    l.prefs.mode = Mode::Horizontal;
    for rtl in [false, true] {
        for spacing in [false, true] {
            l.rtl = rtl;
            l.prefs.spacing = spacing;
            comic.layout(l);
            let frames = state.sheets.borrow();
            assert_eq!(frames[0].index, usize::from(rtl));
            assert_eq!(
                frames[1].frame.origin.x - frames[0].frame.origin.x - frames[0].frame.size.width,
                l.gap()
            );
        }
    }
}

#[cfg(test)]
pub(super) fn check_canvas_selection(view: &NSView, heading: &str) {
    use objc2_app_kit::{NSEventModifierFlags, NSEventType, NSPasteboard, NSPasteboardTypeString};
    let canvas = view.downcast_ref::<Canvas>().unwrap();
    let sheet = canvas.ivars().sheets.borrow()[0];
    let frame = sheet.frame;
    let (y, end) = if let Content::Djvu(book) = &canvas.ivars().content {
        assert!(book.highlights(sheet, false).is_some());
        (960. / 4200., 0.25)
    } else {
        (60. / ebook::PAPER.height, 0.95)
    };
    let window = canvas.window().unwrap();
    let event = |kind, x: f64| {
        let point = NSPoint::new(
            frame.origin.x + x * frame.size.width,
            frame.origin.y + y * frame.size.height,
        );
        NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind, canvas.convertPoint_toView(point, None), NSEventModifierFlags::empty(),
            0., window.windowNumber(), None, 1, 1, 1.).unwrap()
    };
    canvas.mouseDown(&event(NSEventType::LeftMouseDown, 0.05));
    canvas.mouseDragged(&event(NSEventType::LeftMouseDragged, end));
    canvas.mouseUp(&event(NSEventType::LeftMouseUp, end));
    let board = NSPasteboard::pasteboardWithUniqueName();
    canvas.copy_to(&board);
    let copied = board
        .stringForType(unsafe { NSPasteboardTypeString })
        .unwrap();
    assert_eq!(copied.to_string(), heading);
}
