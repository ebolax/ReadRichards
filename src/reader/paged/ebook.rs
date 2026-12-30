//! Fixed-page ebook layout. All ranges refer to byte offsets in the same UTF-8 string.
use super::{archive, epub, fb2, mobi};
use crate::{i18n::t, window::rect};
use cosmic_text::{
    Attrs, AttrsList, BidiParagraphs, Family, FontSystem, LayoutGlyph, ShapeLine, Shaping, Weight,
    Wrap,
};
use objc2::rc::Retained;
use objc2_app_kit::NSImage;
use objc2_foundation::{NSPoint, NSRect, NSSize};
use std::{
    cell::{Cell, RefCell},
    ops::Range,
    path::Path,
};

mod paint;
pub(crate) const PAPER: NSSize = NSSize::new(595., 842.);
const MARGIN: f64 = 48.;
const WIDTH: f64 = PAPER.width - 2. * MARGIN;
const HEIGHT: f64 = PAPER.height - 2. * MARGIN;

thread_local! {
    // Discover installed fonts once across Library scans and Reader sessions.
    static FONTS: RefCell<FontSystem> = RefCell::new(FontSystem::new());
}

pub(super) enum Block {
    Paragraph { text: String, heading: bool },
    PageBreak,
    Picture(Retained<NSImage>, NSSize),
}

pub(super) fn picture(bytes: &[u8], pixels: &mut usize, paper: NSSize) -> Option<Block> {
    let image = archive::image(bytes)?;
    let rep = image.representations().firstObject()?;
    let (w, h) = (rep.pixelsWide() as usize, rep.pixelsHigh() as usize);
    let area = w.checked_mul(h)?;
    if !(1..=64_000_000).contains(&area) {
        return None;
    }
    *pixels = pixels.checked_sub(area)?;
    let (w, h) = (w as f64, h as f64);
    let scale = (paper.width / w).min((paper.height - 32.) / h).min(1.);
    Some(Block::Picture(image, NSSize::new(w * scale, h * scale)))
}

struct Line {
    top: f64,
    height: f64,
    baseline: f32,
    glyphs: Vec<LayoutGlyph>,
}

#[derive(Default)]
struct Page {
    range: Range<usize>,
    lines: Vec<Line>,
    pictures: Vec<(Retained<NSImage>, NSRect)>,
}

pub(crate) struct Ebook {
    text: String,
    pages: Vec<Page>,
    matches: RefCell<Vec<Range<usize>>>,
    selection: RefCell<Range<usize>>,
    anchor: Cell<Option<usize>>,
    paint: RefCell<paint::Cache>,
}

#[derive(Default)]
struct Layout {
    pages: Vec<Page>,
    text: String,
    y: f64,
}

impl Layout {
    fn reserve(&mut self, start: usize, height: f64) -> (&mut Page, f64) {
        if self.pages.is_empty() || self.y + height > HEIGHT {
            if let Some(page) = self.pages.last_mut() {
                page.range.end = start;
            }
            self.pages.push(Page {
                range: start..start,
                ..Page::default()
            });
            self.y = 0.;
        }
        let top = self.y + MARGIN;
        self.y += height;
        (self.pages.last_mut().unwrap(), top)
    }

    fn append(&mut self, block: Block, fonts: &mut FontSystem) {
        if !self.text.is_empty() && !matches!(block, Block::PageBreak) {
            self.text.push_str("\n\n");
            self.y += 12.;
        }
        match block {
            Block::PageBreak => self.y = HEIGHT,
            Block::Picture(image, size) => {
                let (page, y) = self.reserve(self.text.len(), size.height);
                page.pictures.push((
                    image,
                    rect((PAPER.width - size.width) / 2., y, size.width, size.height),
                ));
                self.text.push('\u{fffc}');
            }
            Block::Paragraph { text, heading } => {
                let (size, weight) = if heading {
                    (21., Weight::BOLD)
                } else {
                    (15., Weight::NORMAL)
                };
                let attrs =
                    AttrsList::new(&Attrs::new().family(Family::Name("Georgia")).weight(weight));
                for (i, para) in BidiParagraphs::new(&text).enumerate() {
                    if i > 0 {
                        self.text.push('\n');
                    }
                    let base = self.text.len();
                    self.text.push_str(para);
                    let shape = ShapeLine::new(fonts, para, &attrs, Shaping::Advanced, 4);
                    for mut line in
                        shape.layout(size, Some(WIDTH as f32), Wrap::WordOrGlyph, None, None)
                    {
                        let height = (size * 1.43).max(line.max_ascent + line.max_descent);
                        let mut start = self.text.len();
                        for glyph in &mut line.glyphs {
                            glyph.start += base;
                            glyph.end += base;
                            start = start.min(glyph.start);
                        }
                        let (page, top) = self.reserve(start, height as f64);
                        page.lines.push(Line {
                            top,
                            height: height as f64,
                            baseline: top as f32
                                + (height + line.max_ascent - line.max_descent) / 2.,
                            glyphs: line.glyphs,
                        });
                    }
                }
            }
        }
    }
}

impl Ebook {
    pub fn open(path: &Path, format: &str) -> Result<Self, &'static str> {
        let paper = NSSize::new(WIDTH, HEIGHT);
        let blocks = match format {
            "epub" => epub::import(path, paper).ok_or_else(|| t("error.epub"))?,
            "mobi" => mobi::import(path, format, paper).ok_or_else(|| t("error.mobi"))?,
            "fb2" => fb2::import(path, paper).ok_or_else(|| t("error.fb2"))?,
            "azw3" => mobi::import(path, format, paper).ok_or_else(|| t("error.azw3"))?,
            _ => return Err(t("error.format")),
        };
        Self::from_blocks(blocks)
    }

    fn from_blocks(blocks: Vec<Block>) -> Result<Self, &'static str> {
        let mut layout = Layout::default();
        FONTS.with_borrow_mut(|fonts| {
            for block in blocks {
                layout.append(block, fonts);
            }
        });
        layout
            .pages
            .last_mut()
            .ok_or_else(|| t("error.empty"))?
            .range
            .end = layout.text.len();
        Ok(Self {
            text: layout.text,
            pages: layout.pages,
            matches: RefCell::default(),
            selection: RefCell::default(),
            anchor: Cell::default(),
            paint: RefCell::default(),
        })
    }

    pub fn count(&self) -> usize {
        self.pages.len()
    }

    #[cfg(test)]
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn search(&self, query: &str) {
        self.selection.replace(0..0);
        self.anchor.set(None);
        let mut hits = self.matches.borrow_mut();
        hits.clear();
        if !query.is_empty()
            && let Ok(pattern) = regex::RegexBuilder::new(&regex::escape(query))
                .case_insensitive(true)
                .build()
        {
            hits.extend(pattern.find_iter(&self.text).map(|m| m.range()));
        }
    }

    pub fn match_count(&self) -> usize {
        self.matches.borrow().len()
    }

    pub fn select_match(&self, index: usize) -> Option<usize> {
        let hit = self.matches.borrow().get(index)?.clone();
        let page = self.pages.partition_point(|p| p.range.end <= hit.start);
        self.selection.replace(hit);
        Some(page)
    }

    pub fn select_page(&self, index: usize) -> bool {
        self.selection.replace(self.pages[index].range.clone());
        self.has_selection()
    }

    pub fn has_selection(&self) -> bool {
        self.text[self.selection.borrow().clone()]
            .chars()
            .any(|c| c != '\u{fffc}' && !c.is_whitespace())
    }

    pub fn selected_text(&self) -> Option<String> {
        let selected = self
            .text
            .get(self.selection.borrow().clone())?
            .replace('\u{fffc}', "");
        (!selected.is_empty()).then_some(selected)
    }

    fn caret(&self, page: usize, point: NSPoint) -> usize {
        let page = &self.pages[page];
        let x = (point.x - MARGIN) as f32;
        let line = page
            .lines
            .iter()
            .filter(|l| !l.glyphs.is_empty())
            .min_by(|a, b| {
                let distance = |l: &Line| (l.top + l.height * 0.5 - point.y).abs();
                distance(a).total_cmp(&distance(b))
            });
        let Some(line) = line else {
            return page.range.start;
        };
        // Glyphs in RTL paragraphs can run from right to left in the vector.
        let distance = |g: &LayoutGlyph| (g.x - x).max(x - g.x - g.w).max(0.);
        let g = line
            .glyphs
            .iter()
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
            .unwrap();
        if (x < g.x + g.w / 2.) != g.level.is_rtl() {
            g.start
        } else {
            g.end
        }
    }

    pub fn drag(&self, index: usize, point: NSPoint, begin: bool) {
        let pos = self.caret(index, point);
        if begin {
            self.anchor.set(Some(pos));
        }
        if let Some(anchor) = self.anchor.get() {
            self.selection.replace(anchor.min(pos)..anchor.max(pos));
        }
    }

    pub fn end_drag(&self) {
        self.anchor.set(None);
    }
}

#[cfg(test)]
pub(super) fn check_layout() {
    let paragraph = |text: &str| Block::Paragraph {
        text: text.to_owned(),
        heading: false,
    };
    let long = "Çizgi roman 文字 ".repeat(400);
    let book =
        Ebook::from_blocks(vec![paragraph("مرحبا"), paragraph(&long), paragraph("End")]).unwrap();
    book.drag(0, NSPoint::new(PAPER.width, MARGIN), true);
    book.drag(0, NSPoint::new(0., MARGIN), false);
    book.end_drag();
    assert_eq!(book.selected_text().as_deref(), Some("مرحبا"));
    assert!(book.count() > 1);
    let mut result = String::new();
    for page in 0..book.count() {
        assert!(book.select_page(page));
        result.push_str(&book.selected_text().unwrap());
    }
    assert_eq!(result, book.text());
    book.search("end");
    assert_eq!(book.select_match(0), Some(book.count() - 1));
    assert_eq!(book.selected_text().as_deref(), Some("End"));
}
