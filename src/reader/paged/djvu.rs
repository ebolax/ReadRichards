//! Self-contained DjVu pages and their optional embedded text zones.
use super::{Sheet, selection::Selection};
use crate::{i18n::t, window::rect};
use djvu_rs::{Document, ParseOptions, ResourceLimits, TextZone, TextZoneKind};
use objc2::{AnyThread, rc::Retained};
use objc2_app_kit::{NSBezierPath, NSBitmapImageRep, NSColor, NSDeviceRGBColorSpace, NSImage};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use std::{io::Read, ops::Range, path::Path, ptr};

const MAX_FILE: u64 = 512 << 20;
const MAX_TEXT: usize = 8_000_000;

fn parse(path: &Path) -> Option<Document> {
    let file = std::fs::File::open(path).ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > MAX_FILE {
        return None;
    }
    let mut data = Vec::with_capacity(metadata.len() as usize);
    file.take(MAX_FILE + 1).read_to_end(&mut data).ok()?;
    let limits = ResourceLimits::default()
        .with_max_file_bytes(Some(MAX_FILE))
        .with_max_pages(Some(10_000))
        .with_max_components(Some(20_000))
        .with_max_page_pixels(Some(32_000_000))
        .with_max_render_pixels(Some(32_000_000));
    let doc =
        Document::from_bytes_with_options(data, &ParseOptions::default().with_limits(Some(limits)))
            .ok()?;
    (doc.page_count() > 0).then_some(doc)
}

fn render(doc: &Document, index: usize, cover: bool) -> Option<Retained<NSImage>> {
    let page = doc.page(index).ok()?;
    let (w, h) = (page.display_width() as f64, page.display_height() as f64);
    if w == 0. || h == 0. {
        return None;
    }
    let pix = if cover {
        let scale = (240. / w).min(320. / h);
        page.render_to_size(
            (w * scale).round().max(1.) as u32,
            (h * scale).round().max(1.) as u32,
        )
    } else {
        page.render()
    }
    .ok()?;
    // AppKit caches the final image, so discard the intermediate decoded layers.
    doc.inner().page(index).ok()?.evict_render_cache();
    let (w, h) = (pix.width as usize, pix.height as usize);
    if w == 0 || h == 0 || pix.data.len() != w * h * 4 {
        return None;
    }
    // SAFETY: The fresh AppKit bitmap owns h rows of w opaque RGBA pixels.
    let bitmap = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
        NSBitmapImageRep::alloc(),ptr::null_mut(),w as isize,h as isize,8,4,true,false,NSDeviceRGBColorSpace,(w*4) as isize,32)?
    };
    let dst = bitmap.bitmapData();
    if dst.is_null() {
        return None;
    }
    // SAFETY: The source length matches the allocated buffer and they do not overlap.
    unsafe {
        ptr::copy_nonoverlapping(pix.data.as_ptr(), dst, pix.data.len());
    }
    let image = NSImage::initWithSize(NSImage::alloc(), NSSize::new(w as f64, h as f64));
    image.addRepresentation(&bitmap);
    Some(image)
}

pub(super) fn cover(path: &Path) -> Option<Retained<NSImage>> {
    render(&parse(path)?, 0, true)
}

pub(super) fn count(path: &Path) -> Result<usize, &'static str> {
    let doc = parse(path).ok_or_else(|| t("error.djvu"))?;
    render(&doc, 0, true).ok_or_else(|| t("error.djvu"))?;
    Ok(doc.page_count())
}

struct Zone {
    range: Range<usize>,
    bounds: NSRect,
}

struct Page {
    size: NSSize,
    zones: Vec<Zone>,
}

pub(super) struct Book {
    doc: Document,
    pages: Vec<Page>,
    pub index: Selection,
}

// Zones carry substrings, not byte offsets. Match them in reading order.
fn collect(
    zones: &[TextZone],
    page: &djvu_rs::Page<'_>,
    text: &str,
    cursor: &mut usize,
    out: &mut Vec<Zone>,
) {
    for zone in zones {
        if !zone.children.is_empty() && zone.kind != TextZoneKind::Word {
            collect(&zone.children, page, text, cursor, out);
            continue;
        }
        let word = zone.text.trim();
        if word.is_empty() {
            continue;
        }
        let Some(offset) = text[*cursor..].find(word) else {
            continue;
        };
        let start = *cursor + offset;
        *cursor = start + word.len();
        let r = zone
            .rect
            .rotate(page.width(), page.height(), page.rotation());
        if r.x.saturating_add(r.width) > page.display_width()
            || r.y.saturating_add(r.height) > page.display_height()
        {
            continue;
        }
        out.push(Zone {
            range: start..*cursor,
            bounds: rect(r.x as f64, r.y as f64, r.width as f64, r.height as f64),
        });
    }
}

impl Book {
    pub fn open(path: &Path) -> Result<Self, &'static str> {
        let doc = parse(path).ok_or_else(|| t("error.djvu"))?;
        let mut text = String::new();
        let mut ranges = Vec::new();
        let mut pages = Vec::new();
        for i in 0..doc.page_count() {
            let page = doc.page(i).map_err(|_| t("error.djvu"))?;
            let size = NSSize::new(page.display_width().into(), page.display_height().into());
            if size.width == 0. || size.height == 0. {
                return Err(t("error.djvu"));
            }
            let mut zones = Vec::new();
            let start = text.len();
            let source = doc.inner().page(i).map_err(|_| t("error.djvu"))?;
            if let Ok(Some(layer)) = source.text_layer_shared()
                && !layer.text.trim().is_empty()
            {
                if start + layer.text.len() > MAX_TEXT {
                    return Err(t("error.djvu"));
                }
                text.push_str(&layer.text);
                let mut cursor = start;
                collect(&layer.zones, &page, &text, &mut cursor, &mut zones);
                text.push('\n');
            }
            source.evict_render_cache();
            ranges.push(start..text.len());
            pages.push(Page { size, zones });
        }
        Ok(Self {
            doc,
            pages,
            index: Selection::new(text, ranges),
        })
    }

    pub fn size(&self, i: usize) -> NSSize {
        self.pages[i].size
    }
    pub fn image(&self, i: usize) -> Option<Retained<NSImage>> {
        render(&self.doc, i, false)
    }
    pub fn count(&self) -> usize {
        self.pages.len()
    }

    pub fn caret(&self, i: usize, p: NSPoint) -> usize {
        let distance = |z: &Zone| {
            let r = z.bounds;
            let dx = (r.origin.x - p.x)
                .max(p.x - r.origin.x - r.size.width)
                .max(0.);
            let dy = (r.origin.y - p.y)
                .max(p.y - r.origin.y - r.size.height)
                .max(0.);
            dx * dx + dy * dy
        };
        let Some(zone) = self.pages[i]
            .zones
            .iter()
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
        else {
            return self.index.pages[i].start;
        };
        if p.x < zone.bounds.origin.x + zone.bounds.size.width / 2. {
            zone.range.start
        } else {
            zone.range.end
        }
    }

    pub fn highlights(&self, sheet: Sheet, draw: bool) -> Option<NSRect> {
        let selected = self.index.selection.borrow();
        let hits = self.index.matches.borrow();
        if selected.is_empty() && hits.is_empty() {
            return None;
        }
        let page = &self.pages[sheet.index];
        let frame = sheet.frame;

        for zone in &page.zones {
            let overlaps = |r: &Range<usize>| {
                !r.is_empty() && r.start < zone.range.end && r.end > zone.range.start
            };
            let active = overlaps(&selected);
            if !active
                && (!draw
                    || !hits
                        .get(hits.partition_point(|r| r.end <= zone.range.start))
                        .is_some_and(overlaps))
            {
                continue;
            }
            let b = zone.bounds;
            let (x, y, w, h) = (
                b.origin.x / page.size.width,
                b.origin.y / page.size.height,
                b.size.width / page.size.width,
                b.size.height / page.size.height,
            );
            let (x, y, w, h) = if sheet.rotate {
                (1. - y - h, x, h, w)
            } else {
                (x, y, w, h)
            };
            let r = rect(
                frame.origin.x + x * frame.size.width,
                frame.origin.y + y * frame.size.height,
                w * frame.size.width,
                h * frame.size.height,
            );
            if !draw {
                return Some(r);
            }
            if active {
                NSColor::systemBlueColor()
                    .colorWithAlphaComponent(0.3)
                    .setFill();
            } else {
                NSColor::systemYellowColor()
                    .colorWithAlphaComponent(0.45)
                    .setFill();
            }
            NSBezierPath::fillRect(r);
        }
        None
    }
}
