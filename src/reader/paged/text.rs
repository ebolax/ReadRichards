//! Import Word, OpenDocument Text, RTF and plain text into the same read-only TextKit layout.
//! No page is sent to PDFKit, Vision or a text recognition service.
use crate::i18n::t;
use objc2::{AnyThread, MainThreadOnly, rc::Retained, runtime::AnyObject};
use objc2_app_kit::{
    NSAffineTransformNSAppKitAdditions, NSAppearance, NSAppearanceCustomization,
    NSAppearanceNameAqua, NSAttributedStringDocumentFormats, NSBackgroundColorAttributeName,
    NSBezierPath, NSColor, NSDocFormatTextDocumentType, NSDocumentTypeDocumentOption, NSFont,
    NSFontAttributeName, NSFontWeightRegular, NSImage, NSLayoutManager,
    NSOfficeOpenXMLTextDocumentType, NSOpenDocumentTextDocumentType, NSRTFTextDocumentType,
    NSTextContainer, NSTextStorage, NSTextView, NSView,
};
use objc2_foundation::{
    MainThreadMarker, NSAffineTransform, NSAttributedString, NSData, NSDictionary, NSPoint,
    NSRange, NSRect, NSSize, NSString, NSStringCompareOptions, NSURL,
};
use std::{
    cell::{OnceCell, RefCell},
    path::Path,
    ptr,
};

// Fixed A4 pages keep saved page numbers independent of window size and zoom.
pub(super) const PAPER: NSSize = NSSize::new(595., 842.);
const MARGIN: f64 = 48.;

struct Page {
    container: Retained<NSTextContainer>,
    range: NSRange,
    view: OnceCell<(Retained<NSView>, Retained<NSTextView>)>,
}

pub(super) struct TextDocument {
    storage: Retained<NSTextStorage>,
    manager: Retained<NSLayoutManager>,
    pages: Vec<Page>,
    matches: RefCell<Vec<NSRange>>,
}

fn plain_text(bytes: &[u8]) -> Option<Retained<NSAttributedString>> {
    // Keep markup literal. Only infer UTF-16 when byte order is explicit.
    let decoded;
    let text = match bytes {
        [0xff, 0xfe, ..] | [0xfe, 0xff, ..] => {
            let read = if bytes[0] == 0xff {
                u16::from_le_bytes
            } else {
                u16::from_be_bytes
            };
            let (units, remainder) = bytes[2..].as_chunks::<2>();
            if !remainder.is_empty() {
                return None;
            }
            decoded = char::decode_utf16(units.iter().copied().map(read))
                .collect::<Result<String, _>>()
                .ok()?;
            decoded.as_str()
        }
        _ => std::str::from_utf8(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes)).ok()?,
    };
    if text.contains('\0') {
        return None;
    }
    // SAFETY: NSFontAttributeName takes an NSFont. A fixed-width font keeps
    // indentation independent of the user's interface font preference.
    unsafe {
        let font = NSFont::monospacedSystemFontOfSize_weight(13., NSFontWeightRegular);
        let attrs =
            NSDictionary::<NSString, AnyObject>::from_slices(&[NSFontAttributeName], &[&font]);
        Some(NSAttributedString::initWithString_attributes(
            NSAttributedString::alloc(),
            &NSString::from_str(text),
            Some(&attrs),
        ))
    }
}

impl TextDocument {
    pub fn open(path: &Path, format: &str) -> Result<Self, &'static str> {
        let invalid = t(match format {
            "txt" => "error.txt",
            "epub" => "error.epub",
            "odt" => "error.odt",
            "rtf" => "error.rtf",
            _ => "error.word",
        });
        if !path.is_file() {
            return Err(invalid);
        }
        if format == "epub" {
            let content = super::epub::import(path, Self::body()).ok_or(invalid)?;
            return Self::paginate(&content, invalid);
        }
        let url = NSURL::from_file_path(path).ok_or(invalid)?;
        let data = NSData::initWithContentsOfURL(NSData::alloc(), &url).ok_or(invalid)?;
        let content = Self::import(&data, format).ok_or(invalid)?;
        Self::paginate(&content, invalid)
    }

    fn import(data: &NSData, format: &str) -> Option<Retained<NSAttributedString>> {
        // Pin the importer. Do not let a renamed HTML or plain text document
        // fall through to automatic format detection.
        // SAFETY: The local NSData is immutable. The document type option
        // takes a system NSString constant for the selected rich text importer.
        unsafe {
            let bytes = data.as_bytes_unchecked();
            // Older Word exporters also save RTF under .doc and can append
            // a C string terminator after the closing brace and line ending.
            let kind = match format {
                "rtf" | "doc" if bytes.starts_with(br"{\rtf") => {
                    let end = bytes.trim_ascii_end();
                    let body = end.strip_suffix(&[0]).unwrap_or(end).trim_ascii_end();
                    if !body.ends_with(b"}") {
                        return None;
                    }
                    NSRTFTextDocumentType
                }
                "doc" if bytes.starts_with(b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1") => {
                    NSDocFormatTextDocumentType
                }
                "docx" if bytes.starts_with(b"PK\x03\x04") => NSOfficeOpenXMLTextDocumentType,
                "odt" if bytes.starts_with(b"PK\x03\x04") => NSOpenDocumentTextDocumentType,
                "txt" => return plain_text(bytes),
                _ => return None,
            };
            let options = NSDictionary::<NSString, AnyObject>::from_slices(
                &[NSDocumentTypeDocumentOption],
                &[kind],
            );
            NSAttributedString::initWithData_options_documentAttributes_error(
                NSAttributedString::alloc(),
                data,
                &options,
                None,
            )
            .ok()
        }
    }

    fn paginate(content: &NSAttributedString, invalid: &'static str) -> Result<Self, &'static str> {
        if content.string().to_string().trim().is_empty() {
            return Err(t("error.empty"));
        }
        let storage = NSTextStorage::new();
        storage.setAttributedString(content);
        let manager = NSLayoutManager::new();
        storage.addLayoutManager(&manager);
        let total = manager.numberOfGlyphs();
        let mut end = 0;
        let mut pages = Vec::new();
        while end < total {
            let container = NSTextContainer::initWithSize(NSTextContainer::alloc(), Self::body());
            container.setLineFragmentPadding(0.);
            container.setWidthTracksTextView(false);
            container.setHeightTracksTextView(false);
            manager.addTextContainer(&container);
            manager.ensureLayoutForTextContainer(&container);
            let glyphs = manager.glyphRangeForTextContainer(&container);
            if glyphs.location + glyphs.length <= end {
                return Err(invalid);
            }
            end = glyphs.location + glyphs.length;
            // SAFETY: Glyphs belong to this manager and no output pointer is requested.
            let range = unsafe {
                manager.characterRangeForGlyphRange_actualGlyphRange(glyphs, ptr::null_mut())
            };
            pages.push(Page {
                container,
                range,
                view: OnceCell::new(),
            });
        }
        if pages.is_empty() {
            return Err(t("error.empty"));
        }
        Ok(Self {
            storage,
            manager,
            pages,
            matches: RefCell::default(),
        })
    }

    fn body() -> NSSize {
        NSSize::new(PAPER.width - 2. * MARGIN, PAPER.height - 2. * MARGIN)
    }
    pub fn count(&self) -> usize {
        self.pages.len()
    }

    #[allow(deprecated)]
    pub fn cover(&self) -> Retained<NSImage> {
        let scale = 320. / PAPER.height;
        let image = NSImage::initWithSize(
            NSImage::alloc(),
            NSSize::new((PAPER.width * scale).ceil(), 320.),
        );
        image.lockFocusFlipped(true);
        NSColor::whiteColor().setFill();
        NSBezierPath::fillRect(NSRect::new(NSPoint::ZERO, image.size()));
        let transform = NSAffineTransform::transform();
        transform.scaleBy(scale);
        transform.concat();
        let glyphs = self
            .manager
            .glyphRangeForTextContainer(&self.pages[0].container);
        let origin = NSPoint::new(MARGIN, MARGIN);
        self.manager
            .drawBackgroundForGlyphRange_atPoint(glyphs, origin);
        self.manager.drawGlyphsForGlyphRange_atPoint(glyphs, origin);
        image.unlockFocus();
        image
    }

    fn make_view(page: &Page, mtm: MainThreadMarker) -> (Retained<NSView>, Retained<NSTextView>) {
        let paper = NSView::initWithFrame(NSView::alloc(mtm), NSRect::new(NSPoint::ZERO, PAPER));
        // SAFETY: Use the system Aqua appearance for ink on white paper.
        paper.setAppearance(
            NSAppearance::appearanceNamed(unsafe { NSAppearanceNameAqua }).as_deref(),
        );
        let text = NSTextView::initWithFrame_textContainer(
            NSTextView::alloc(mtm),
            NSRect::new(NSPoint::new(MARGIN, MARGIN), Self::body()),
            Some(&page.container),
        );
        text.setEditable(false);
        text.setSelectable(true);
        text.setAllowsUndo(false);
        text.setDrawsBackground(false);
        text.setHorizontallyResizable(false);
        text.setVerticallyResizable(false);
        text.setTextContainerInset(NSSize::ZERO);
        paper.addSubview(&text);
        (paper, text)
    }

    pub fn hide_pages(&self) {
        for page in &self.pages {
            if let Some((paper, _)) = page.view.get() {
                paper.setHidden(true);
            }
        }
    }

    pub fn place(&self, parent: &NSView, index: usize, frame: NSRect) {
        let page = &self.pages[index];
        let (paper, _) = page.view.get_or_init(|| {
            let pair = Self::make_view(page, parent.mtm());
            parent.addSubview(&pair.0);
            pair
        });
        paper.setFrame(frame);
        paper.setBoundsSize(PAPER);
        paper.setHidden(false);
    }

    pub fn select(&self, index: usize, range: NSRange) -> bool {
        let Some((_, text)) = self.pages[index].view.get() else {
            return false;
        };
        let Some(window) = text.window() else {
            return false;
        };
        window.makeFirstResponder(Some(text));
        text.setSelectedRange(range);
        text.scrollRangeToVisible(range);
        true
    }

    pub fn select_page(&self, index: usize) -> bool {
        self.select(index, self.pages[index].range)
    }

    pub fn selected_text(&self) -> Option<String> {
        // TextKit shares one selection across the linked text containers.
        let (_, text) = self.pages.iter().find_map(|p| p.view.get())?;
        let range = text.selectedRange();
        (range.length > 0).then(|| self.storage.string().substringWithRange(range).to_string())
    }

    pub fn search(&self, query: &str) {
        let string = self.storage.string();
        let mut matches = self.matches.borrow_mut();
        matches.clear();
        // SAFETY: NSBackgroundColorAttributeName takes an NSColor. All ranges
        // are UTF-16 offsets returned by NSString over this same text storage.
        unsafe {
            self.manager.removeTemporaryAttribute_forCharacterRange(
                NSBackgroundColorAttributeName,
                NSRange::new(0, string.length()),
            );
        }
        if let Some((_, text)) = self.pages.iter().find_map(|p| p.view.get()) {
            text.setSelectedRange(NSRange::new(0, 0));
        }
        if query.is_empty() {
            return;
        }
        let query = NSString::from_str(query);
        let color = NSColor::systemYellowColor().colorWithAlphaComponent(0.45);
        let mut start = 0;
        while start < string.length() {
            let range = string.rangeOfString_options_range(
                &query,
                NSStringCompareOptions::CaseInsensitiveSearch,
                NSRange::new(start, string.length() - start),
            );
            if range.length == 0 {
                break;
            }
            unsafe {
                self.manager.addTemporaryAttribute_value_forCharacterRange(
                    NSBackgroundColorAttributeName,
                    &color,
                    range,
                );
            }
            matches.push(range);
            start = range.location + range.length;
        }
    }

    pub fn match_count(&self) -> usize {
        self.matches.borrow().len()
    }
    pub fn hit(&self, index: usize) -> Option<(usize, NSRange)> {
        let range = *self.matches.borrow().get(index)?;
        let page = self
            .pages
            .partition_point(|p| p.range.location + p.range.length <= range.location);
        (page < self.pages.len()).then_some((page, range))
    }
}
