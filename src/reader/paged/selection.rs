//! Search and selection share UTF-8 byte offsets across rendered pages.
use std::{
    cell::{Cell, RefCell},
    ops::Range,
};

#[derive(Default)]
pub(super) struct Selection {
    pub text: String,
    pub pages: Vec<Range<usize>>,
    pub matches: RefCell<Vec<Range<usize>>>,
    pub selection: RefCell<Range<usize>>,
    anchor: Cell<Option<usize>>,
}

impl Selection {
    pub fn new(text: String, pages: Vec<Range<usize>>) -> Self {
        Self {
            text,
            pages,
            ..Self::default()
        }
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
        let page = self.pages.partition_point(|p| p.end <= hit.start);
        self.selection.replace(hit);
        Some(page)
    }

    pub fn select_page(&self, index: usize) -> bool {
        self.selection.replace(self.pages[index].clone());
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

    pub fn drag(&self, pos: usize, begin: bool) {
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
