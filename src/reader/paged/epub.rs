//! Read EPUB resources in memory. XHTML is data, never a web view or a file URL.
use super::archive;
use objc2::{AnyThread, rc::Retained, runtime::AnyObject};
use objc2_app_kit::{
    NSAttributedStringAttachmentConveniences, NSFont, NSFontAttributeName, NSTextAttachment,
};
use objc2_foundation::{
    NSAttributedString, NSDictionary, NSMutableAttributedString, NSPoint, NSRect, NSSize, NSString,
    ns_string,
};
use percent_encoding::percent_decode_str;
use quick_xml::escape::{resolve_html5_entity, resolve_xml_entity};
use roxmltree::{Document, Node, ParsingOptions};
use std::{collections::HashMap, fs::File, io::Read, path::Path};
use zip::ZipArchive;

struct Book {
    zip: ZipArchive<File>,
    remaining_bytes: u64,
    pixels: usize,
    output: Retained<NSMutableAttributedString>,
    paper: NSSize,
    line: String,
    space: bool,
}

// Resolve URI references against the containing ZIP entry, never the host filesystem.
fn resolve(base: &str, href: &str) -> Option<String> {
    let path = href.split(['#', '?']).next()?;
    let path = percent_decode_str(path).decode_utf8().ok()?;
    if path.is_empty() || path.starts_with('/') || path.contains([':', '\\', '\0']) {
        return None;
    }
    let mut parts: Vec<_> = base.split('/').collect();
    parts.pop();
    for part in path.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

// EPUB 2 XHTML uses named characters from an external DTD. Resolve them
// locally as numeric XML references so quotes and markup stay literal.
fn normalize_entities(source: String) -> String {
    if !source.contains('&') {
        return source;
    }
    let mut out = String::with_capacity(source.len());
    let mut rest = source.as_str();
    while let Some(pos) = rest.find(['&', '<']) {
        out.push_str(&rest[..pos]);
        rest = &rest[pos..];
        let terminator = if rest.starts_with("<![CDATA[") {
            Some("]]>")
        } else if rest.starts_with("<!--") {
            Some("-->")
        } else {
            None
        };
        if let Some(end) = terminator {
            let len = rest.find(end).map_or(rest.len(), |n| n + end.len());
            out.push_str(&rest[..len]);
            rest = &rest[len..];
            continue;
        }
        if let Some(tail) = rest.strip_prefix('&')
            && let Some(len) = tail.find(|c: char| !c.is_ascii_alphanumeric())
            && tail.as_bytes()[len] == b';'
            && resolve_xml_entity(&tail[..len]).is_none()
            && let Some(value) = resolve_html5_entity(&tail[..len])
        {
            use std::fmt::Write;
            for c in value.chars() {
                write!(out, "&#{};", c as u32).unwrap();
            }
            rest = &tail[len + 1..];
        } else {
            out.push_str(&rest[..1]);
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

fn xml(input: &str) -> Option<Document<'_>> {
    // Permit the XHTML doctype, but never load a DTD or expand custom entities.
    if input.contains("<!ENTITY") {
        return None;
    }
    Document::parse_with_options(
        input,
        ParsingOptions {
            allow_dtd: true,
            nodes_limit: 200_000,
            ..Default::default()
        },
    )
    .ok()
}

impl Book {
    fn read(&mut self, name: &str, limit: u64) -> Option<Vec<u8>> {
        let entry = self.zip.by_name(name).ok()?;
        let size = entry.size();
        if size > limit || !entry.is_file() {
            return None;
        }
        self.remaining_bytes = self.remaining_bytes.checked_sub(size)?;
        let mut bytes = Vec::new();
        entry.take(size + 1).read_to_end(&mut bytes).ok()?;
        (bytes.len() as u64 == size).then_some(bytes)
    }

    fn markup(&mut self, name: &str) -> Option<String> {
        let s = String::from_utf8(self.read(name, 8 << 20)?).ok()?;
        Some(normalize_entities(s))
    }

    fn append_block(&self, block: &NSAttributedString) {
        if self.output.length() != 0 {
            self.output
                .appendAttributedString(&NSAttributedString::from_nsstring(ns_string!("\n\n")));
        }
        self.output.appendAttributedString(block);
    }

    fn flush(&mut self, heading: bool) {
        self.space = false;
        if self.line.is_empty() {
            return;
        }
        let font = if heading {
            NSFont::boldSystemFontOfSize(21.)
        } else {
            NSFont::systemFontOfSize(15.)
        };
        // SAFETY: The font attribute takes an NSFont.
        unsafe {
            let attrs =
                NSDictionary::<NSString, AnyObject>::from_slices(&[NSFontAttributeName], &[&font]);
            let text = NSAttributedString::initWithString_attributes(
                NSAttributedString::alloc(),
                &NSString::from_str(&self.line),
                Some(&attrs),
            );
            self.append_block(&text);
        }
        self.line.clear();
    }

    fn picture(&mut self, chapter: &str, src: &str) -> Option<()> {
        let bytes = self.read(&resolve(chapter, src)?, 32 << 20)?;
        let image = archive::image(&bytes)?;
        let rep = image.representations().firstObject()?;
        let (w, h) = (rep.pixelsWide() as usize, rep.pixelsHigh() as usize);
        let area = w.checked_mul(h)?;
        if !(1..=64_000_000).contains(&area) {
            return None;
        }
        self.pixels = self.pixels.checked_sub(area)?;
        let (w, h) = (w as f64, h as f64);
        let scale = (self.paper.width / w)
            .min((self.paper.height - 32.) / h)
            .min(1.);
        let attachment = NSTextAttachment::new();
        attachment.setImage(Some(&image));
        attachment.setBounds(NSRect::new(
            NSPoint::ZERO,
            NSSize::new(w * scale, h * scale),
        ));
        self.append_block(&NSAttributedString::attributedStringWithAttachment(
            &attachment,
        ));
        Some(())
    }

    fn render(&mut self, node: Node<'_, '_>, chapter: &str, depth: usize) -> Option<()> {
        if depth > 96 || self.output.length() + self.line.len() > 8_000_000 {
            return None;
        }
        if node.is_text() {
            for c in node.text()?.chars() {
                if c.is_ascii_whitespace() {
                    self.space = !self.line.is_empty();
                } else {
                    if self.space {
                        self.line.push(' ');
                    }
                    self.space = false;
                    self.line.push(c);
                }
            }
            return Some(());
        }
        let tag = node.tag_name().name();
        if !node.is_element()
            || node.has_attribute("hidden")
            || matches!(
                tag,
                "head" | "script" | "style" | "iframe" | "template" | "noscript"
            )
        {
            return Some(());
        }
        let heading = matches!(tag, "h1" | "h2" | "h3" | "h4" | "h5" | "h6");
        let block = heading
            || matches!(
                tag,
                "p" | "div"
                    | "section"
                    | "article"
                    | "li"
                    | "tr"
                    | "blockquote"
                    | "pre"
                    | "figcaption"
                    | "body"
                    | "img"
                    | "image"
            );
        if block {
            self.flush(false);
        }
        match tag {
            "br" => {
                self.line.push('\n');
                self.space = false;
            }
            "td" | "th" if !self.line.is_empty() => self.line.push('\t'),
            "img" | "image" => {
                let src = node
                    .attributes()
                    .find(|a| matches!(a.name(), "src" | "href"));
                if src.and_then(|a| self.picture(chapter, a.value())).is_none() {
                    self.line.push_str(node.attribute("alt").unwrap_or(""));
                }
            }
            _ => {}
        }
        for child in node.children() {
            self.render(child, chapter, depth + 1)?;
        }
        if block {
            self.flush(heading);
        }
        Some(())
    }
}

pub(super) fn import(path: &Path, paper: NSSize) -> Option<Retained<NSMutableAttributedString>> {
    let file = File::open(path).ok()?;
    if file.metadata().ok()?.len() > 512 << 20 {
        return None;
    }
    let zip = ZipArchive::new(file).ok()?;
    if zip.len() > 20_000 {
        return None;
    }
    let mut book = Book {
        zip,
        remaining_bytes: 128 << 20,
        pixels: 128_000_000,
        paper,
        output: NSMutableAttributedString::new(),
        line: String::new(),
        space: false,
    };
    if book.read("mimetype", 64)? != b"application/epub+zip" {
        return None;
    }
    let container = book.markup("META-INF/container.xml")?;
    let container = xml(&container)?;
    let root = container.descendants().find(|n| {
        n.has_tag_name("rootfile")
            && n.attribute("media-type") == Some("application/oebps-package+xml")
    })?;
    let package = root.attribute("full-path")?;
    let opf = book.markup(package)?;
    let package_node = xml(&opf)?;
    let root = package_node.root_element();
    if !root.has_tag_name("package") {
        return None;
    }
    let manifest = root.children().find(|n| n.has_tag_name("manifest"))?;
    let mut items = HashMap::new();
    for item in manifest.children().filter(|n| n.has_tag_name("item")) {
        if items.insert(item.attribute("id")?, item).is_some() {
            return None;
        }
    }
    let spine = root.children().find(|n| n.has_tag_name("spine"))?;
    for entry in spine.children().filter(|n| n.has_tag_name("itemref")) {
        if entry.attribute("linear") == Some("no") {
            continue;
        }
        let item = items.get(entry.attribute("idref")?)?;
        let chapter = resolve(package, item.attribute("href")?)?;
        let source = book.markup(&chapter)?;
        let doc = xml(&source)?;
        let content = match item.attribute("media-type")? {
            "application/xhtml+xml" | "text/html" => doc
                .root_element()
                .children()
                .find(|n| n.has_tag_name("body"))?,
            "image/svg+xml" => doc.root_element(),
            _ => return None,
        };
        book.render(content, &chapter, 0)?;
        book.flush(false);
    }
    (book.output.length() <= 8_000_000).then_some(book.output)
}

#[cfg(test)]
pub(super) fn check_book(root: &Path) {
    use std::io::Write;
    use zip::{ZipWriter, write::SimpleFileOptions};

    let path = root.join("Illustrated.epub");
    let mut zip = ZipWriter::new(File::create(&path).unwrap());
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, text) in [
        ("mimetype", "application/epub+zip"),
        (
            "META-INF/container.xml",
            r#"<container><rootfiles><rootfile full-path="Book/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#,
        ),
        (
            "Book/content.opf",
            r#"<package><manifest>
            <item id="a" href="a.xhtml" media-type="application/xhtml+xml"/>
            <item id="z" href="Text/z%20first.xhtml#start" media-type="application/xhtml+xml"/>
            <item id="extra" href="notes.xhtml" media-type="application/xhtml+xml"/>
            </manifest><spine><itemref idref="z"/><itemref idref="extra" linear="no"/><itemref idref="a"/></spine></package>"#,
        ),
        (
            "Book/a.xhtml",
            r#"<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.1//EN" "http://www.w3.org/TR/xhtml11/DTD/xhtml11.dtd">
        <html><body><p>&ldquo;Son&nbsp;bölüm&rdquo; &mdash; &#8230; &amp;ldquo; <![CDATA[&rdquo;]]></p></body></html>"#,
        ),
        (
            "Book/Text/z first.xhtml",
            r#"<html><head><title>Hidden</title></head><body>
            <h1>İlk <em>bölüm</em> &amp; 文字</h1><script>Hidden</script>
            <img src="../art.tif" alt="Missing"/>
            <img src="https://example.org/image.png" alt="Offline"/>
            </body></html>"#,
        ),
    ] {
        zip.start_file(name, options).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.start_file("Book/art.tif", options).unwrap();
    zip.write_all(&std::fs::read(root.join("part/10.tif")).unwrap())
        .unwrap();
    zip.finish().unwrap();
    let book = import(&path, NSSize::new(499., 746.)).unwrap();
    let text = book.string().to_string();
    assert_eq!(
        text.lines().filter(|s| !s.is_empty()).collect::<Vec<_>>(),
        [
            "İlk bölüm & 文字",
            "\u{fffc}",
            "Offline",
            "“Son\u{a0}bölüm” — … &ldquo; &rdquo;"
        ]
    );
    assert_eq!(super::count(&path, "epub"), Ok(1));
    assert!(super::cover(&path, "epub").unwrap().isValid());
    assert!(resolve("Book/file.xhtml", "../../outside").is_none());
    assert!(resolve("Book/file.xhtml", "file:///outside").is_none());
    assert!(xml(r#"<!DOCTYPE html [<!ENTITY x "hidden">]><html>&x;</html>"#).is_none());
}
