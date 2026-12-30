//! Rasterize visible ebook pages in Rust. AppKit composites the transparent ink,
//! selection overlays and embedded pictures in the shared flipped viewport.
use super::{Ebook, FONTS, MARGIN, PAPER, Page};
use crate::window::rect;
use cosmic_text::{Color, SwashCache};
use objc2::{AnyThread, rc::Retained};
use objc2_app_kit::{
    NSBezierPath, NSBitmapImageRep, NSColor, NSCompositingOperation, NSDeviceRGBColorSpace, NSImage,
};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use std::{ops::Range, ptr};

pub(super) struct Cache {
    scale: f32,
    glyphs: SwashCache,
    pages: Vec<(usize, Retained<NSBitmapImageRep>)>,
}

impl Default for Cache {
    fn default() -> Self {
        Self {
            scale: 0.,
            glyphs: SwashCache::new(),
            pages: Vec::new(),
        }
    }
}

impl Cache {
    fn raster(
        &mut self,
        index: usize,
        page: &Page,
        scale: f32,
    ) -> Option<Retained<NSBitmapImageRep>> {
        if self.scale != scale {
            self.scale = scale;
            self.pages.clear();
            self.glyphs = SwashCache::new();
        }
        if let Some(i) = self.pages.iter().position(|p| p.0 == index) {
            let entry = self.pages.remove(i);
            let image = entry.1.clone();
            self.pages.push(entry);
            return Some(image);
        }
        let w = (PAPER.width as f32 * scale).round() as usize;
        let h = (PAPER.height as f32 * scale).round() as usize;
        // SAFETY: AppKit owns the non-planar RGBA buffer. Only this new bitmap
        // is accessed while filling its pixels, before it is cached or drawn.
        let bitmap = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(),ptr::null_mut(),w as isize,h as isize,8,4,true,false,NSDeviceRGBColorSpace,(w*4) as isize,32)?
        };
        let data = bitmap.bitmapData();
        if data.is_null() {
            return None;
        }
        // SAFETY: Each of h rows contains exactly w pixels of four bytes each.
        let pixels = unsafe { std::slice::from_raw_parts_mut(data, w * h * 4) };
        pixels.fill(0);
        FONTS.with_borrow_mut(|fonts| {
            for line in &page.lines {
                for glyph in &line.glyphs {
                    let g = glyph.physical((MARGIN as f32 * scale, line.baseline * scale), scale);
                    if self.glyphs.image_cache.len() > 4096 {
                        self.glyphs.image_cache.clear();
                    }
                    self.glyphs.with_pixels(
                        fonts,
                        g.cache_key,
                        Color::rgb(32, 32, 34),
                        |dx, dy, color| {
                            let x = (g.x + dx) as usize;
                            let y = (g.y + dy) as usize;
                            if x >= w || y >= h || color.a() == 0 {
                                return;
                            }
                            let offset = (y * w + x) * 4;
                            let dest = &mut pixels[offset..offset + 4];
                            let alpha = u32::from(color.a());
                            for (dst, src) in
                                dest.iter_mut().zip([color.r(), color.g(), color.b(), 255])
                            {
                                *dst = ((u32::from(src) * alpha
                                    + u32::from(*dst) * (255 - alpha)
                                    + 127)
                                    / 255) as u8;
                            }
                        },
                    );
                }
            }
        });
        if self.pages.len() == 3 {
            self.pages.remove(0);
        }
        self.pages.push((index, bitmap.clone()));
        Some(bitmap)
    }
}

fn project(frame: NSRect, r: NSRect) -> NSRect {
    let sx = frame.size.width / PAPER.width;
    let sy = frame.size.height / PAPER.height;
    rect(
        frame.origin.x + r.origin.x * sx,
        frame.origin.y + r.origin.y * sy,
        r.size.width * sx,
        r.size.height * sy,
    )
}

impl Ebook {
    pub fn selection_rect(&self, index: usize, frame: NSRect) -> Option<NSRect> {
        let range = self.index.selection.borrow();
        for line in &self.pages[index].lines {
            let mut left = f32::INFINITY;
            let mut right = f32::NEG_INFINITY;
            for g in &line.glyphs {
                if g.start < range.end && g.end > range.start {
                    left = left.min(g.x);
                    right = right.max(g.x + g.w);
                }
            }
            if left < right {
                return Some(project(
                    frame,
                    rect(
                        MARGIN + left as f64,
                        line.top,
                        (right - left) as f64,
                        line.height,
                    ),
                ));
            }
        }
        None
    }

    pub fn draw(&self, index: usize, frame: NSRect, backing: f64) {
        let page = &self.pages[index];
        NSColor::whiteColor().setFill();
        NSBezierPath::fillRect(frame);
        let hits = self.index.matches.borrow();
        let hits = &hits[hits.partition_point(|r| r.end <= page.range.start)..];
        let selected = self.index.selection.borrow();
        let yellow = NSColor::systemYellowColor().colorWithAlphaComponent(0.45);
        let blue = NSColor::systemBlueColor().colorWithAlphaComponent(0.3);
        if !hits.is_empty() || !selected.is_empty() {
            for line in &page.lines {
                for g in &line.glyphs {
                    let overlaps =
                        |r: &Range<usize>| !r.is_empty() && g.start < r.end && g.end > r.start;
                    if overlaps(&selected) {
                        blue.setFill();
                    } else if hits
                        .get(hits.partition_point(|r| r.end <= g.start))
                        .is_some_and(overlaps)
                    {
                        yellow.setFill();
                    } else {
                        continue;
                    }
                    NSBezierPath::fillRect(project(
                        frame,
                        rect(MARGIN + g.x as f64, line.top, g.w as f64, line.height),
                    ));
                }
            }
        }
        let scale =
            ((frame.size.width * backing / PAPER.width * 4.).ceil() / 4.).clamp(1., 4.) as f32;
        // SAFETY: Both draw calls use the entire source in a flipped context with no hints.
        unsafe {
            if !page.lines.is_empty()
                && let Some(ink) = self.paint.borrow_mut().raster(index, page, scale)
            {
                ink.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
                    frame,
                    NSRect::ZERO,
                    NSCompositingOperation::SourceOver,
                    1.,
                    true,
                    None,
                );
            }
            for (image, r) in &page.pictures {
                image.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
                    project(frame, *r),
                    NSRect::ZERO,
                    NSCompositingOperation::SourceOver,
                    1.,
                    true,
                    None,
                );
            }
        }
    }

    #[allow(deprecated)]
    pub fn cover(&self) -> Retained<NSImage> {
        let size = NSSize::new((PAPER.width * 320. / PAPER.height).ceil(), 320.);
        let image = NSImage::initWithSize(NSImage::alloc(), size);
        image.lockFocusFlipped(true);
        self.draw(0, NSRect::new(NSPoint::ZERO, size), 2.);
        image.unlockFocus();
        image
    }
}
