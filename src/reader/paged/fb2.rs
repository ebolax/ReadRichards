//! FictionBook 2. Resolve only local references to embedded binary elements.
use super::ebook::{self, Block};
use base64::{Engine, engine::general_purpose::STANDARD};
use encoding_rs::{Encoding, UTF_8};
use objc2::rc::Retained;
use objc2_app_kit::NSImage;
use objc2_foundation::NSSize;
use quick_xml::{Reader, events::Event};
use roxmltree::{Document, Node, ParsingOptions};
use std::{collections::HashMap, fs::File, io::Read, path::Path};

fn read(path: &Path) -> Option<String> {
    const LIMIT: u64 = 64 << 20;
    let metadata = path.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > LIMIT {
        return None;
    }
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > LIMIT {
        return None;
    }

    // Older FB2 books often declare Windows-1251. Read the declaration as
    // bytes before parsing the full document, giving a Unicode BOM priority.
    let encoding = if let Some((encoding, _)) = Encoding::for_bom(&bytes) {
        encoding
    } else if let Event::Decl(decl) = Reader::from_reader(bytes.as_slice()).read_event().ok()? {
        match decl.encoding() {
            Some(label) => Encoding::for_label(&label.ok()?)?,
            None => UTF_8,
        }
    } else {
        UTF_8
    };
    let (text, errors) = encoding.decode_with_bom_removal(&bytes);
    if errors {
        return None;
    }
    Some(text.into_owned())
}

fn parse(xml: &str) -> Option<Document<'_>> {
    let doc = Document::parse_with_options(
        xml,
        ParsingOptions {
            allow_dtd: false,
            nodes_limit: 200_000,
            ..Default::default()
        },
    )
    .ok()?;
    let root = doc.root_element();
    if !root.has_tag_name("FictionBook")
        || !matches!(
            root.tag_name().namespace(),
            None | Some("http://www.gribuser.ru/xml/fictionbook/2.0")
        )
    {
        return None;
    }
    Some(doc)
}

fn reference<'a>(node: Node<'a, '_>) -> Option<&'a str> {
    node.attribute(("http://www.w3.org/1999/xlink", "href"))
        .or_else(|| node.attribute("href"))?
        .strip_prefix('#')
        .filter(|id| !id.is_empty())
}

fn picture(
    binary: Node<'_, '_>,
    paper: NSSize,
    pixels: &mut usize,
    budget: &mut usize,
) -> Option<Block> {
    let mut encoded = Vec::new();
    for text in binary
        .children()
        .filter(Node::is_text)
        .filter_map(|n| n.text())
    {
        *budget = budget.checked_sub(text.len())?;
        encoded.extend(text.bytes().filter(|b| !b.is_ascii_whitespace()));
        if encoded.len() > (32 << 20) * 4 / 3 + 4 {
            return None;
        }
    }
    let bytes = STANDARD.decode(encoded).ok()?;
    if bytes.len() > 32 << 20 {
        return None;
    }
    ebook::picture(&bytes, pixels, paper)
}

pub(super) fn cover(path: &Path) -> Option<Retained<NSImage>> {
    let xml = read(path)?;
    let doc = parse(&xml)?;
    let root = doc.root_element();
    let mut node = root;
    for tag in ["description", "title-info", "coverpage", "image"] {
        node = node.children().find(|child| child.has_tag_name(tag))?;
    }
    let id = reference(node)?;
    let binary = root
        .children()
        .find(|n| n.has_tag_name("binary") && n.attribute("id") == Some(id))?;
    let Block::Picture(image, _) = picture(binary, ebook::PAPER, &mut 64_000_000, &mut (64 << 20))?
    else {
        return None;
    };
    Some(image)
}

struct Body<'a, 'input> {
    images: HashMap<&'a str, Node<'a, 'input>>,
    paper: NSSize,
    pixels: usize,
    budget: usize,
    blocks: Vec<Block>,
    text: String,
    text_bytes: usize,
}

impl Body<'_, '_> {
    fn flush(&mut self, heading: bool) {
        let text = self.text.trim();
        if !text.is_empty() {
            self.blocks.push(Block::Paragraph {
                text: text.to_owned(),
                heading,
            });
        }
        self.text.clear();
    }

    fn render(&mut self, node: Node<'_, '_>, heading: bool, depth: usize) -> Option<()> {
        if depth > 96 || self.blocks.len() >= 100_000 {
            return None;
        }
        let tag = node.tag_name().name();
        let heading = heading || matches!(tag, "title" | "subtitle");
        let block = matches!(
            tag,
            "p" | "v"
                | "subtitle"
                | "text-author"
                | "date"
                | "tr"
                | "title"
                | "section"
                | "empty-line"
        );
        if block {
            self.flush(heading);
        }
        if tag == "image" {
            let image = reference(node)
                .and_then(|id| self.images.get(id))
                .and_then(|binary| {
                    picture(*binary, self.paper, &mut self.pixels, &mut self.budget)
                });
            if let Some(image) = image {
                self.flush(heading);
                self.blocks.push(image);
            } else if let Some(alt) = node.attribute("alt") {
                self.append(alt)?;
            }
            return Some(());
        }
        if matches!(tag, "td" | "th") && !self.text.is_empty() {
            self.text.push('\t');
        }
        let mut section = false;
        for child in node.children() {
            if child.is_text() {
                if matches!(
                    tag,
                    "p" | "v"
                        | "subtitle"
                        | "text-author"
                        | "date"
                        | "td"
                        | "th"
                        | "strong"
                        | "emphasis"
                        | "style"
                        | "a"
                        | "strikethrough"
                        | "sub"
                        | "sup"
                        | "code"
                ) {
                    self.append(child.text()?)?;
                }
            } else if child.is_element()
                && !matches!(
                    child.tag_name().name(),
                    "binary" | "stylesheet" | "script" | "description"
                )
            {
                if tag == "body" && child.has_tag_name("section") {
                    if section {
                        self.page_break();
                    }
                    section = true;
                }
                self.render(child, heading, depth + 1)?;
            }
        }
        if block {
            self.flush(heading);
        }
        Some(())
    }

    fn append(&mut self, text: &str) -> Option<()> {
        self.text_bytes += text.len();
        if self.text_bytes > 8_000_000 {
            return None;
        }
        for ch in text.chars() {
            if !ch.is_ascii_whitespace() {
                self.text.push(ch);
            } else if !self.text.is_empty() && !self.text.ends_with([' ', '\t']) {
                self.text.push(' ');
            }
        }
        Some(())
    }

    fn page_break(&mut self) {
        self.flush(false);
        if !self.blocks.is_empty() && !matches!(self.blocks.last(), Some(Block::PageBreak)) {
            self.blocks.push(Block::PageBreak);
        }
    }
}

pub(super) fn import(path: &Path, paper: NSSize) -> Option<Vec<Block>> {
    let xml = read(path)?;
    let doc = parse(&xml)?;
    let root = doc.root_element();
    let mut body = Body {
        images: root
            .children()
            .filter(|node| node.has_tag_name("binary"))
            .filter_map(|n| Some((n.attribute("id")?, n)))
            .collect(),
        paper,
        pixels: 128_000_000,
        budget: 128 << 20,
        blocks: Vec::new(),
        text: String::new(),
        text_bytes: 0,
    };
    for node in root.children().filter(|n| n.has_tag_name("body")) {
        body.page_break();
        body.render(node, false, 0)?;
    }
    body.flush(false);
    (!body.blocks.is_empty()).then_some(body.blocks)
}

#[cfg(test)]
pub(super) fn check_book(root: &Path) {
    use std::fs;
    let path = root.join("Illustrated.fb2");
    let encoded = STANDARD.encode(fs::read(root.join("part/10.tif")).unwrap());
    let xml = format!(
        r##"<?xml version="1.0" encoding="windows-1251"?>
<FictionBook xmlns="http://www.gribuser.ru/xml/fictionbook/2.0" xmlns:l="http://www.w3.org/1999/xlink">
<description><title-info><book-title>Metadata</book-title>
<coverpage><image l:href="#pic"/></coverpage></title-info></description>
<body><section><title><p>Книга</p></title>
<p>One <emphasis>two</emphasis> &amp; three</p>
<image l:href="#pic"/><image l:href="https://example.invalid/pic" alt="Offline"/>
<poem><stanza><v>First</v><v>Second</v></stanza></poem></section></body>
<body name="notes"><section><p>Примечания</p></section></body>
<binary id="pic" content-type="image/tiff">{}
{}</binary>
</FictionBook>"##,
        &encoded[..20],
        &encoded[20..]
    );
    let (bytes, _, errors) = encoding_rs::WINDOWS_1251.encode(&xml);
    assert!(!errors);
    fs::write(&path, bytes).unwrap();
    assert!(cover(&path).unwrap().isValid());
    let book = ebook::Ebook::open(&path, "fb2").unwrap();
    assert_eq!(book.count(), 2);
    assert_eq!(
        book.text(),
        "Книга\n\nOne two & three\n\n\u{fffc}\n\nOffline\n\nFirst\n\nSecond\n\nПримечания"
    );
    book.index.search("ПРИМЕЧАНИЯ");
    assert_eq!(book.index.select_match(0), Some(1));
    for invalid in [
        "<html><body><p>Not a book</p></body></html>",
        "<FictionBook><description><p>Metadata only</p></description></FictionBook>",
        "<!DOCTYPE FictionBook [<!ENTITY x 'hidden'>]><FictionBook><body><p>&x;</p></body></FictionBook>",
    ] {
        fs::write(&path, invalid).unwrap();
        assert!(super::count(&path, "fb2").is_err());
        assert!(super::cover(&path, "fb2").is_none());
    }
}
