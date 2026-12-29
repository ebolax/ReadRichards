use crate::i18n::t;
use std::cell::{Cell, RefCell};

use objc2::{
    AnyThread, DefinedClass, MainThreadOnly, define_class, msg_send,
    rc::{Retained, Weak},
    runtime::{AnyObject, ProtocolObject},
    sel,
};
use objc2_app_kit::{NSColor, NSView, NSWindow};
use objc2_foundation::{
    NSArray, NSCopying, NSNotification, NSNotificationCenter, NSObject,
    NSObjectNSDelayedPerforming, NSObjectProtocol, NSRange, NSRect, NSString,
    NSStringCompareOptions, NSURL,
};
use objc2_pdf_kit::{
    PDFDocument, PDFDocumentDelegate, PDFSelection, PDFView, PDFViewPageChangedNotification,
};

use super::layout::Layout;
use super::{DocumentReader, Reader, ReaderCapabilities};
use objc2_foundation::{NSEdgeInsets, NSPoint, NSSize};
use objc2_pdf_kit::{PDFDisplayBox, PDFDisplayMode};

pub(super) struct State {
    controller: RefCell<Option<Weak<Reader>>>,
    document: Retained<PDFDocument>,
    view: Retained<PDFView>,
    count: usize,
    rtl: bool,
    last_layout: Cell<Option<Layout>>,
    rotated: Cell<Option<(usize, isize)>>,
    query: RefCell<String>,
    matches: RefCell<Vec<Retained<PDFSelection>>>,
    searching: Cell<bool>,
    restart: Cell<bool>,
}

define_class!(
    // SAFETY: AppKit owns the main run loop. The app retains one controller per open PDF.
    #[unsafe(super = NSObject)]
    #[name = "ReadRichardsPdfReader"]
    #[thread_kind = MainThreadOnly]
    #[ivars = State]
    pub(super) struct PdfReader;

    unsafe impl NSObjectProtocol for PdfReader {}

    unsafe impl PDFDocumentDelegate for PdfReader {
        #[unsafe(method(didMatchString:))]
        fn matched(&self, hit: &PDFSelection) {
            let s = self.ivars();
            if !s.searching.get() || s.restart.get() { return; }
            let highlight = hit.copy();
            unsafe { highlight.setColor(Some(&NSColor::systemYellowColor().colorWithAlphaComponent(0.45))) };
            s.matches.borrow_mut().push(highlight);
            if s.matches.borrow().len() == 1 {
                self.notify_results();
            }
        }

        #[unsafe(method(documentDidEndDocumentFind:))]
        fn finished(&self, _: &NSNotification) {
            let s = self.ivars();
            if s.restart.get() { return; }
            s.searching.set(false);
            // Highlight the results once. Keep the editable user selection separate.
            let highlights = NSArray::from_retained_slice(&s.matches.borrow());
            unsafe { s.view.setHighlightedSelections(Some(&highlights)) };
            self.notify_results();
        }
    }

    impl PdfReader {
        #[unsafe(method(resumeSearch:))]
        fn resume_search(&self, _: Option<&AnyObject>) {
            self.resume_when_idle();
        }

        #[unsafe(method(pageChanged:))]
        fn page_changed(&self, _: &NSNotification) {
            if let Some(reader) = self.controller() && reader.native_page_changed() {
                // PDFKit may still be updating its scroll view during the notification.
                unsafe { self.performSelector_withObject_afterDelay(sel!(refreshLayout:),None,0.); }
            }
        }

        #[unsafe(method(refreshLayout:))]
        fn refresh_layout(&self,_:Option<&AnyObject>){
            if let Some(reader)=self.controller() && let Some(old)=self.ivars().last_layout.get() {
                let page=reader.page();
                let new=reader.layout(page);
                if old.page!=new.page && (!new.continuous() || old.rotate || new.rotate || old.steps>1 || new.steps>1) {
                    reader.render(page);
                }
            }
        }

    }
);

pub(crate) fn load_pdf(url: &NSURL) -> Result<(Retained<PDFDocument>, usize), &'static str> {
    if !url.isFileURL() {
        return Err(t("error.local"));
    }
    // SAFETY: Validate the new PDF on the main thread before replacing the current view.
    unsafe {
        let doc = PDFDocument::initWithURL(PDFDocument::alloc(), url).ok_or(t("error.readable"))?;
        if doc.isLocked() {
            return Err(t("error.password"));
        }
        let count = doc.pageCount();
        if count == 0 {
            return Err(t("error.empty"));
        }
        Ok((doc, count))
    }
}

impl PdfReader {
    pub(super) fn open(
        window: &NSWindow,
        url: &NSURL,
        area: NSRect,
    ) -> Result<Retained<Self>, &'static str> {
        let mtm = window.mtm();
        let (document, count) = load_pdf(url)?;
        // SAFETY: PDFView is initialized on the AppKit thread with a valid content rect.
        let view = unsafe { PDFView::initWithFrame(PDFView::alloc(mtm), area) };
        let this = Self::alloc(mtm).set_ivars(State {
            rtl: reads_right_to_left(&document),
            document,
            view,
            controller: RefCell::default(),
            count,
            last_layout: Cell::new(None),
            rotated: Cell::new(None),
            query: RefCell::default(),
            matches: RefCell::default(),
            searching: Cell::new(false),
            restart: Cell::new(false),
        });
        // SAFETY: NSObject's designated initializer takes no arguments.
        Ok(unsafe { msg_send![super(this), init] })
    }

    fn sheet_size(&self, number: usize) -> NSSize {
        let s = self.ivars();
        // SAFETY: The page belongs to the active document.
        unsafe {
            let Some(page) = s.document.pageAtIndex(number - 1) else {
                return NSSize::new(1., 1.);
            };
            let mut size = page.boundsForBox(PDFDisplayBox::CropBox).size;
            let angle = s
                .rotated
                .get()
                .filter(|(n, _)| *n == number)
                .map_or_else(|| page.rotation(), |(_, angle)| angle);
            if angle.rem_euclid(180) == 90 {
                std::mem::swap(&mut size.width, &mut size.height);
            }
            size
        }
    }

    fn controller(&self) -> Option<Retained<Reader>> {
        self.ivars().controller.borrow().as_ref()?.load()
    }

    fn notify_results(&self) {
        if let Some(reader) = self.controller() {
            reader.results_changed();
        }
    }

    fn schedule_resume(&self) {
        // SAFETY: resumeSearch: accepts nil and detach cancels queued callbacks.
        unsafe { self.performSelector_withObject_afterDelay(sel!(resumeSearch:), None, 0.02) };
    }

    fn resume_when_idle(&self) {
        let s = self.ivars();
        if unsafe { s.document.isFinding() } {
            self.schedule_resume();
            return;
        }
        s.restart.set(false);
        s.searching.set(false);
        self.start_search();
    }

    fn start_search(&self) {
        let s = self.ivars();
        let query = NSString::from_str(&s.query.borrow());
        if query.length() > 0 {
            s.searching.set(true);
            // SAFETY: PDFKit delivers the asynchronous results to this document's delegate.
            unsafe {
                s.document.beginFindString_withOptions(
                    &query,
                    NSStringCompareOptions::CaseInsensitiveSearch,
                );
            }
        }
        self.notify_results();
    }
}

impl DocumentReader for Retained<PdfReader> {
    fn view(&self) -> &NSView {
        &self.ivars().view
    }

    fn page_count(&self) -> usize {
        self.ivars().count
    }

    fn capabilities(&self) -> ReaderCapabilities {
        ReaderCapabilities {
            search: true,
            selection: true,
        }
    }

    fn attach(&self, controller: &Retained<Reader>) {
        let s = self.ivars();
        s.controller.replace(Some(Weak::from_retained(controller)));
        // SAFETY: The observer and document delegate are scoped to this controller.
        // Both are removed before the old reader is released.
        unsafe {
            s.view.setDocument(Some(&s.document));
            s.view.setAutoScales(true);
            s.document
                .setDelegate(Some(ProtocolObject::from_ref(&**self)));
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                self,
                sel!(pageChanged:),
                Some(PDFViewPageChangedNotification),
                Some(&s.view),
            );
        }
    }

    fn detach(&self) {
        let s = self.ivars();
        s.controller.take();
        // SAFETY: Disconnect callbacks before cancelling a potentially active search.
        unsafe {
            NSNotificationCenter::defaultCenter().removeObserver_name_object(
                self,
                Some(PDFViewPageChangedNotification),
                Some(&s.view),
            );
            NSObject::cancelPreviousPerformRequestsWithTarget(self);
            s.document.setDelegate(None);
            s.document.cancelFindString();
        }
    }

    fn page(&self) -> usize {
        let s = self.ivars();
        // SAFETY: currentPage belongs to the document displayed in this view.
        unsafe {
            s.view
                .currentPage()
                .map(|page| s.document.indexForPage(&page))
                .filter(|&index| index < s.count)
                .unwrap_or(0)
                + 1
        }
    }

    fn rtl(&self) -> bool {
        self.ivars().rtl
    }

    fn wide(&self, page: usize) -> bool {
        let size = self.sheet_size(page);
        size.width > 1.15 * size.height
    }

    fn layout(&self, l: Layout) {
        let s = self.ivars();
        s.last_layout.set(Some(l));
        let view = &s.view;
        // SAFETY: All page indices are validated by Reader. These are in-memory
        // display changes only. Never write the modified document to disk.
        unsafe {
            let Some(page) = s.document.pageAtIndex(l.page - 1) else {
                return;
            };
            let mode = if l.pair {
                PDFDisplayMode::TwoUp
            } else if l.continuous() {
                PDFDisplayMode::SinglePageContinuous
            } else {
                PDFDisplayMode::SinglePage
            };
            if let Some((old, angle)) = s.rotated.get()
                && (old != l.page || !l.rotate)
            {
                if let Some(sheet) = s.document.pageAtIndex(old - 1) {
                    sheet.setRotation(angle);
                }
                s.rotated.set(None);
                view.layoutDocumentView();
            }
            if l.rotate && s.rotated.get().is_none() {
                let angle = page.rotation();
                s.rotated.set(Some((l.page, angle)));
                page.setRotation((angle + 90) % 360);
                view.layoutDocumentView();
            }
            let gap = l.gap() / 2.;
            view.setAutoScales(false);
            if view.displayMode() != mode {
                view.setDisplayMode(mode);
            }
            view.setDisplaysAsBook(l.pair && l.page.is_multiple_of(2));
            view.setDisplaysRTL(l.rtl && l.pair);
            view.setDisplaysPageBreaks(gap > 0.);
            view.setPageBreakMargins(NSEdgeInsets {
                top: gap,
                bottom: gap,
                left: gap,
                right: gap,
            });
            let scale = if l.continuous() {
                // The continuous document frame spans every page. Fit the current sheet.
                let mut viewport = view
                    .documentView()
                    .and_then(|v| v.enclosingScrollView())
                    .map_or(view.bounds().size, |scroll| scroll.contentSize());
                viewport.width -= l.gap();
                viewport.height -= l.gap();
                let mut size = self.sheet_size(l.page);
                if l.rotate {
                    std::mem::swap(&mut size.width, &mut size.height);
                }
                l.scale(viewport, size)
            } else {
                // Measure the target page or spread with PDFKit's actual margins.
                // The previous zoom's scrollbars must not shrink the new fit.
                view.layoutDocumentView();
                self.go(l.page);
                let Some(doc) = view.documentView() else {
                    return;
                };
                let viewport = doc
                    .enclosingScrollView()
                    .map_or(view.bounds().size, |scroll| scroll.bounds().size);
                // Round inward so a floating-point overshoot cannot trigger AppKit scrollers.
                l.scale(viewport, doc.frame().size).next_down()
            };
            view.setMinScaleFactor(scale.min(0.01));
            view.setMaxScaleFactor(scale.max(20.));
            view.setScaleFactor(scale);
            if l.continuous() {
                self.go(l.page);
            }
            if l.steps > 1 {
                let (x, y) = l.center();
                let sheet =
                    view.convertRect_fromPage(page.boundsForBox(PDFDisplayBox::CropBox), &page);
                let window = view.bounds().size;
                let w = window.width.min(sheet.size.width) * 0.98;
                let h = window.height.min(sheet.size.height) * 0.98;
                let y = if view.isFlipped() { y } else { 1. - y };
                let target = crate::window::rect(
                    sheet.origin.x
                        + (sheet.size.width * x - w / 2.).clamp(0., sheet.size.width - w),
                    sheet.origin.y
                        + (sheet.size.height * y - h / 2.).clamp(0., sheet.size.height - h),
                    w,
                    h,
                );
                view.goToRect_onPage(view.convertRect_toPage(target, &page), &page);
            }
        }
    }

    fn go(&self, number: usize) {
        let s = self.ivars();
        // SAFETY: The UI is one-based. PDFKit uses zero-based indices.
        unsafe {
            if let Some(page) = s.document.pageAtIndex(number - 1) {
                s.view.goToPage(&page);
            }
        }
    }

    fn pan(&self, from: NSPoint, to: NSPoint) {
        let view = &self.ivars().view;
        // SAFETY: PDFKit owns the attached document view on the main thread.
        let Some(scroll) =
            (unsafe { view.documentView() }).and_then(|doc| doc.enclosingScrollView())
        else {
            return;
        };
        let clip = scroll.contentView();
        // Converting both points handles flipped clip views and display scaling.
        let a = clip.convertPoint_fromView(from, None);
        let b = clip.convertPoint_fromView(to, None);
        let mut bounds = clip.bounds();
        bounds.origin.x += a.x - b.x;
        bounds.origin.y += a.y - b.y;
        clip.scrollToPoint(clip.constrainBoundsRect(bounds).origin);
        scroll.reflectScrolledClipView(&clip);
    }

    fn zoom_at(&self, point: NSPoint, ratio: f64) -> bool {
        let view = &self.ivars().view;
        // SAFETY: The retained page belongs to this PDFView for the entire gesture step.
        unsafe {
            let Some(page) = view.pageForPoint_nearest(point, true) else {
                return false;
            };
            let anchor = view.convertPoint_toPage(point, &page);
            let scale = view.scaleFactor() * ratio;
            view.setMinScaleFactor(scale.min(0.01));
            view.setMaxScaleFactor(scale.max(20.));
            view.setScaleFactor(scale);
            let after = view.convertPoint_fromPage(anchor, &page);
            self.pan(
                view.convertPoint_toView(after, None),
                view.convertPoint_toView(point, None),
            );
        }
        true
    }

    fn select_page_text(&self) -> bool {
        let s = self.ivars();
        // SAFETY: Character count and range both use PDFKit's page-local indices.
        unsafe {
            if let Some(page) = s.view.currentPage()
                && page.numberOfCharacters() > 0
                && let Some(text) =
                    page.selectionForRange(NSRange::new(0, page.numberOfCharacters()))
            {
                s.view.setCurrentSelection(Some(&text));
                true
            } else {
                s.view.clearSelection();
                false
            }
        }
    }

    fn selected_text(&self) -> Option<String> {
        let s = self.ivars();
        // SAFETY: Respect the document's copying permissions.
        unsafe {
            if !s.document.allowsCopying() {
                return None;
            }
            Some(s.view.currentSelection()?.string()?.to_string())
        }
    }

    fn match_count(&self) -> usize {
        self.ivars().matches.borrow().len()
    }

    fn searching(&self) -> bool {
        self.ivars().searching.get()
    }

    fn search(&self, query: &str) {
        let s = self.ivars();
        s.query.replace(query.to_owned());
        s.matches.borrow_mut().clear();
        // PDFKit can cancel without sending an end notification. Let the run
        // loop drain the cancelled scan before starting the latest query.
        unsafe {
            s.view.clearSelection();
            s.view.setHighlightedSelections(None);
            if s.searching.get() {
                if !s.restart.replace(true) {
                    s.document.cancelFindString();
                    self.schedule_resume();
                }
                self.notify_results();
                return;
            }
        }
        self.start_search();
    }

    fn show_match(&self, index: usize) {
        let s = self.ivars();
        let selection = s.matches.borrow()[index].copy();

        // SAFETY: The selection was produced by this view's current document.
        unsafe {
            if let Some(page) = selection.pages().firstObject()
                && let Some(controller) = self.controller()
            {
                let index = s.document.indexForPage(&page);
                if index < s.count {
                    controller.ivars().step.set(0);
                    controller.render(index + 1);
                }
            }
            selection.setColor(None);
            s.view.setCurrentSelection(Some(&selection));
            s.view.scrollSelectionToVisible(None);
        }
    }
}

fn reads_right_to_left(document: &PDFDocument) -> bool {
    use objc2_core_graphics::{CGPDFDictionary, CGPDFDocument};
    use std::{
        ffi::CStr,
        ptr::{self, NonNull},
    };
    // SAFETY: The retained CG document owns both dictionaries and the NUL-terminated name.
    unsafe {
        let Some(pdf) = document.documentRef() else {
            return false;
        };
        let catalog = CGPDFDocument::catalog(Some(&pdf));
        let mut prefs = ptr::null_mut();
        let mut direction = ptr::null();
        !catalog.is_null()
            && CGPDFDictionary::dictionary(
                catalog,
                NonNull::from(c"ViewerPreferences").cast(),
                &mut prefs,
            )
            && !prefs.is_null()
            && CGPDFDictionary::name(prefs, NonNull::from(c"Direction").cast(), &mut direction)
            && !direction.is_null()
            && CStr::from_ptr(direction) == c"R2L"
    }
}
