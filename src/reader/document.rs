//! Main-thread contract for paginated AppKit documents.
use super::layout::Layout;
use super::{Reader, paged, pdf};
use crate::i18n::t;
use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2_app_kit::{NSEvent, NSImage, NSView, NSWindow};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSURL};
use objc2_pdf_kit::PDFDisplayBox;
use std::path::PathBuf;

pub(crate) fn source(url: &NSURL) -> Result<(PathBuf, String), &'static str> {
    let path = url.to_file_path().ok_or(t("error.local"))?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match ext.as_str() {
        "pdf" | "djvu" | "doc" | "docx" | "odt" | "epub" | "mobi" | "azw3" | "fb2" | "rtf"
        | "txt" | "cbz" | "cbr" | "cb7" => Ok((path, ext)),
        _ => Err(t("error.format")),
    }
}

pub(crate) fn page_count(url: &NSURL) -> Result<usize, &'static str> {
    let (path, ext) = source(url)?;
    if ext == "pdf" {
        return Ok(pdf::load_pdf(url)?.1);
    }
    paged::count(&path, &ext)
}

pub(crate) fn cover(url: &NSURL) -> Option<Retained<NSImage>> {
    let (path, ext) = source(url).ok()?;
    if ext != "pdf" {
        return paged::cover(&path, &ext);
    }
    let (pdf, _) = pdf::load_pdf(url).ok()?;
    // SAFETY: A validated PDF has at least one page and stays on the main thread.
    unsafe {
        Some(
            pdf.pageAtIndex(0)?
                .thumbnailOfSize_forBox(NSSize::new(240., 320.), PDFDisplayBox::CropBox),
        )
    }
}

pub(super) fn open(
    window: &NSWindow,
    url: &NSURL,
    area: NSRect,
) -> Result<Box<dyn DocumentReader>, &'static str> {
    let (path, ext) = source(url)?;
    if ext == "pdf" {
        return Ok(Box::new(pdf::PdfReader::open(window, url, area)?));
    }
    Ok(Box::new(paged::Paged::open(
        window.mtm(),
        &path,
        &ext,
        area,
    )?))
}

#[derive(Default, Clone, Copy)]
pub(crate) struct ReaderCapabilities {
    pub search: bool,
    pub selection: bool,
}

pub(super) trait DocumentReader {
    fn view(&self) -> &NSView;
    fn focus_view(&self) -> &NSView {
        self.view()
    }
    fn page_count(&self) -> usize;
    /// All positions crossing this boundary are one-based.
    fn page(&self) -> usize;
    /// Apply the shared layout and navigate to its first visible page.
    fn layout(&self, layout: Layout);
    /// Return false to leave scrolling and native page turns to AppKit.
    fn scroll_wheel(&self, _event: &NSEvent) -> bool {
        false
    }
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
