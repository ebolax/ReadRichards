//! Main-thread contract for paginated AppKit documents.
use super::Reader;
use super::layout::Layout;
use objc2::rc::Retained;
use objc2_app_kit::{NSView, NSWindow};
use objc2_foundation::{NSPoint, NSRect, NSURL};

pub(super) fn open(
    window: &NSWindow,
    url: &NSURL,
    area: NSRect,
) -> Result<Box<dyn DocumentReader>, &'static str> {
    Ok(Box::new(super::pdf::PdfReader::open(window, url, area)?))
}

#[derive(Default, Clone, Copy)]
pub(crate) struct ReaderCapabilities {
    pub search: bool,
    pub selection: bool,
}

pub(super) trait DocumentReader {
    fn view(&self) -> &NSView;
    fn page_count(&self) -> usize;
    /// All positions crossing this boundary are one-based.
    fn page(&self) -> usize;
    fn go(&self, page: usize);
    /// Apply the shared layout and navigate to its first visible page.
    fn layout(&self, layout: Layout);
    /// Move the content between two window coordinates, constrained to the viewport.
    fn pan(&self, _from: NSPoint, _to: NSPoint) {}
    /// Scale around a point in the document view without navigating to the page top.
    fn zoom_at(&self, _point: NSPoint, _ratio: f64) -> bool {
        false
    }
    fn wide(&self, _page: usize) -> bool {
        false
    }
    fn rtl(&self) -> bool {
        false
    }

    /// Report native scrolling and asynchronous results to the controller.
    /// Keep only a weak reference and disconnect before replacement.
    fn attach(&self, _controller: &Retained<Reader>) {}
    fn detach(&self) {}

    fn capabilities(&self) -> ReaderCapabilities {
        ReaderCapabilities::default()
    }
    fn select_page_text(&self) -> bool {
        false
    }
    fn selected_text(&self) -> Option<String> {
        None
    }

    /// Replace pending work and clear old results. An empty query cancels search.
    fn search(&self, _query: &str) {}
    fn searching(&self) -> bool {
        false
    }
    fn match_count(&self) -> usize {
        0
    }
    /// Match indices are zero-based.
    fn show_match(&self, _index: usize) {}
}
