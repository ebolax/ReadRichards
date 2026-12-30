//! DRM-free Mobipocket and Kindle Format 8. All offsets refer to the in-memory Palm database.
mod kf8;
use super::ebook::{self, Block};
use html5gum::{Token, Tokenizer};
use objc2::rc::Retained;
use objc2_app_kit::NSImage;
use objc2_foundation::NSSize;
use std::{fs::File, io::Read, path::Path};

fn short(data: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_be_bytes(data.get(at..at + 2)?.try_into().ok()?) as usize)
}

fn word(data: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?) as usize)
}

struct Book {
    data: Vec<u8>,
    offsets: Vec<usize>,
}

impl Book {
    fn open(path: &Path, format: &str) -> Option<Self> {
        const LIMIT: u64 = 256 << 20;
        let meta = path.metadata().ok()?;
        if !meta.is_file() || meta.len() > LIMIT {
            return None;
        }
        let mut data = Vec::new();
        File::open(path)
            .ok()?
            .take(LIMIT + 1)
            .read_to_end(&mut data)
            .ok()?;
        if data.len() as u64 > LIMIT || data.get(60..68)? != b"BOOKMOBI" {
            return None;
        }
        let count = short(&data, 76)?;
        let mut offsets = Vec::with_capacity(count + 1);
        for i in 0..count {
            let offset = word(&data, 78 + i * 8)?;
            if offset < 78 + count * 8
                || offset >= data.len()
                || offsets.last().is_some_and(|&last| last > offset)
            {
                return None;
            }
            offsets.push(offset);
        }
        offsets.push(data.len());
        let book = Self { data, offsets };
        let h = book.record(0)?;
        let length = word(h, 20)?;
        if short(h, 12)? != 0
            || h.get(16..20)? != b"MOBI"
            || !(96..=h.len() - 16).contains(&length)
            || !matches!((format, word(h, 36)?), ("mobi", 1..=7) | ("azw3", 8))
            || (format == "azw3" && (length < 240 || word(h, 28)? != 65001))
            || !matches!(short(h, 0)?, 1 | 2)
            || !(1..count).contains(&short(h, 8)?)
            || !(1..=16_000_000).contains(&word(h, 4)?)
        {
            return None;
        }
        Some(book)
    }

    fn record(&self, index: usize) -> Option<&[u8]> {
        self.data
            .get(*self.offsets.get(index)?..*self.offsets.get(index + 1)?)
    }

    // EXTH 201 is zero-based relative to the first image. HTML recindex starts at one.
    fn cover_index(&self) -> Option<usize> {
        let h = self.record(0)?;
        let ext = h.get(16 + word(h, 20)?..)?;
        if ext.get(..4)? != b"EXTH" {
            return None;
        }
        let mut records = ext.get(12..word(ext, 4)?)?;
        for _ in 0..word(ext, 8)? {
            let size = word(records, 4)?;
            let value = records.get(8..size)?;
            if word(records, 0)? == 201 {
                return word(value, 0);
            }
            records = records.get(size..)?;
        }
        None
    }

    fn image(&self, index: usize) -> Option<&[u8]> {
        let h = self.record(0)?;
        let first = word(h, 108)?;
        if first <= short(h, 8)? {
            return None;
        }
        self.record(first + index).filter(|b| b.len() <= 32 << 20)
    }

    fn markup(&self) -> Option<String> {
        let h = self.record(0)?;
        let size = word(h, 4)?;
        let flags = if word(h, 20)? >= 228 {
            short(h, 242)?
        } else {
            0
        };
        let compressed = short(h, 0)? == 2;
        let mut output = Vec::with_capacity(size);
        for i in 1..=short(h, 8)? {
            let bytes = payload(self.record(i)?, flags)?;
            if compressed {
                palmdoc(bytes, &mut output, size)?;
            } else {
                if bytes.len() > size - output.len() {
                    return None;
                }
                output.extend_from_slice(bytes);
            }
        }
        // A UTF-8 character can straddle two text records.
        if output.len() != size {
            return None;
        }
        if word(h, 36)? == 8 {
            return kf8::reconstruct(self, &output);
        }
        match word(h, 28)? {
            65001 => String::from_utf8(output).ok(),
            1252 => Some(
                encoding_rs::WINDOWS_1252
                    .decode_without_bom_handling(&output)
                    .0
                    .into_owned(),
            ),
            _ => None,
        }
    }
}

// Strip the variable-length trailing entries and optional multibyte overlap.
fn payload(mut data: &[u8], flags: usize) -> Option<&[u8]> {
    for _ in 0..(flags >> 1).count_ones() {
        let mut size = 0;
        let mut length = None;
        for (i, &b) in data.iter().rev().take(4).enumerate() {
            size |= usize::from(b & 127) << (7 * i);
            if b & 128 != 0 {
                if size <= i {
                    return None;
                }
                length = Some(size);
                break;
            }
        }
        data = data.get(..data.len().checked_sub(length?)?)?;
    }
    if flags & 1 != 0 {
        data = data.get(..data.len().checked_sub(1 + usize::from(data.last()? & 3))?)?;
    }
    Some(data)
}

fn palmdoc(data: &[u8], output: &mut Vec<u8>, limit: usize) -> Option<()> {
    let base = output.len();
    let mut input = data.iter().copied();
    while let Some(b) = input.next() {
        match b {
            1..=8 => {
                for _ in 0..b {
                    output.push(input.next()?);
                }
            }
            0 | 9..=127 => output.push(b),
            128..=191 => {
                let pair = u16::from_be_bytes([b & 63, input.next()?]);
                let distance = usize::from(pair >> 3);
                if distance == 0 || distance > output.len() - base {
                    return None;
                }
                // Back references may overlap the bytes being appended.
                for _ in 0..3 + (pair & 7) {
                    output.push(output[output.len() - distance]);
                }
            }
            _ => output.extend([b' ', b ^ 128]),
        }
        if output.len() > limit {
            return None;
        }
    }
    Some(())
}

pub(super) fn cover(path: &Path, format: &str) -> Option<Retained<NSImage>> {
    let book = Book::open(path, format)?;
    let bytes = book.image(book.cover_index()?)?;
    let Block::Picture(image, _) = ebook::picture(bytes, &mut 64_000_000, ebook::PAPER)? else {
        return None;
    };
    Some(image)
}

pub(super) fn import(path: &Path, format: &str, paper: NSSize) -> Option<Vec<Block>> {
    let book = Book::open(path, format)?;
    let html = book.markup()?;
    let mut blocks = Vec::new();
    let mut line = String::new();
    let mut heading = false;
    let mut skipped = None;
    let mut pixels = 128_000_000;
    let mut total = 0;
    let flush = |blocks: &mut Vec<Block>, line: &mut String, heading| {
        let text = line.trim();
        if !text.is_empty() {
            blocks.push(Block::Paragraph {
                text: text.to_owned(),
                heading,
            });
        }
        line.clear();
    };
    for token in Tokenizer::new(html.as_str()) {
        if total > 8_000_000 || blocks.len() > 100_000 {
            return None;
        }
        let token = token.ok()?;
        if let Some(ref name) = skipped {
            if matches!(token, Token::EndTag(ref end) if &end.name == name) {
                skipped = None;
            }
            continue;
        }
        let (name, start) = match &token {
            Token::StartTag(tag) => (tag.name.0.as_slice(), Some(tag)),
            Token::EndTag(tag) => (tag.name.0.as_slice(), None),
            Token::String(text) => {
                total += text.len();
                for c in std::str::from_utf8(text).ok()?.chars() {
                    if !c.is_ascii_whitespace() {
                        line.push(c);
                    } else if !line.is_empty() && !line.ends_with([' ', '\n']) {
                        line.push(' ');
                    }
                }
                continue;
            }
            _ => continue,
        };
        match name {
            b"head" | b"script" | b"style" | b"iframe" | b"template" | b"noscript" => {
                if let Some(tag) = start
                    && !tag.self_closing
                {
                    skipped = Some(tag.name.clone());
                }
            }
            b"br" if start.is_some() => line.push('\n'),
            b"td" | b"th" if start.is_some() && !line.is_empty() => line.push('\t'),
            b"h1" | b"h2" | b"h3" | b"h4" | b"h5" | b"h6" => {
                flush(&mut blocks, &mut line, heading);
                heading = start.is_some();
            }
            b"p" | b"div" | b"hr" | b"li" | b"tr" | b"blockquote" | b"pre" | b"body"
            | b"mbp:pagebreak" => {
                flush(&mut blocks, &mut line, heading);
                if (name == b"mbp:pagebreak" || (format == "azw3" && name == b"body"))
                    && start.is_some()
                    && !blocks.is_empty()
                    && !matches!(blocks.last(), Some(Block::PageBreak))
                {
                    blocks.push(Block::PageBreak);
                }
            }
            b"img" | b"image" => {
                if let Some(tag) = start {
                    flush(&mut blocks, &mut line, heading);
                    let attr = |key: &[u8]| std::str::from_utf8(tag.attributes.get(key)?).ok();
                    let index = if format == "azw3" {
                        attr(b"src")
                            .or_else(|| attr(b"xlink:href"))
                            .or_else(|| attr(b"href"))
                            .and_then(kf8::resource)
                    } else {
                        attr(b"recindex")
                            .and_then(|s| s.parse::<u32>().ok())
                            .and_then(|n| n.checked_sub(1))
                            .map(|n| n as usize)
                    };
                    let image = index
                        .and_then(|n| book.image(n))
                        .and_then(|bytes| ebook::picture(bytes, &mut pixels, paper));
                    if let Some(image) = image {
                        blocks.push(image);
                    } else if let Some(alt) = attr(b"alt") {
                        total += alt.len();
                        line.push_str(alt);
                    }
                }
            }
            _ => {}
        }
    }
    flush(&mut blocks, &mut line, heading);
    (total <= 8_000_000 && !blocks.is_empty()).then_some(blocks)
}

#[cfg(test)]
pub(super) fn check_book(root: &Path) {
    kf8::check_book(root);
    let mut output = Vec::new();
    palmdoc(&[b'x', 128, 9], &mut output, 5).unwrap();
    assert_eq!(output, b"xxxxx");
    assert!(palmdoc(&[128, 9], &mut output, 10).is_none());
    assert!(payload(&[0xff], 2).is_none());
    let path = root.join("Test.mobi");
    let mut bytes = std::fs::read("samples/sample.mobi").unwrap();
    std::fs::write(&path, &bytes).unwrap();
    let book = Book::open(&path, "mobi").unwrap();
    assert!(cover(&path, "mobi").unwrap().isValid());
    let blocks = import(&path, "mobi", ebook::PAPER).unwrap();
    assert!(blocks.iter().any(|b| matches!(b, Block::Picture(..))));
    assert!(blocks.iter().any(|b| matches!(b, Block::PageBreak)));
    let h = book.offsets[0];
    bytes[h + 13] = 1;
    std::fs::write(&path, &bytes).unwrap();
    assert!(Book::open(&path, "mobi").is_none());
    bytes[h + 13] = 0;
    bytes[86..90].fill(0xff);
    std::fs::write(&path, &bytes).unwrap();
    assert!(Book::open(&path, "mobi").is_none());

    // Two records, no EXTH metadata, no compression and no embedded cover.
    let html =
        b"<h1>Caf\xe9 &amp; tea</h1><script>hidden</script><mbp:pagebreak/><p>\x93Second\x94</p>";
    let mut data = vec![0u8; 96 + 248];
    data[60..68].copy_from_slice(b"BOOKMOBI");
    data[76..78].copy_from_slice(&2u16.to_be_bytes());
    data[78..82].copy_from_slice(&96u32.to_be_bytes());
    data[86..90].copy_from_slice(&344u32.to_be_bytes());
    let h = &mut data[96..];
    h[1] = 1;
    h[4..8].copy_from_slice(&(html.len() as u32).to_be_bytes());
    h[9] = 1;
    h[10..12].copy_from_slice(&4096u16.to_be_bytes());
    h[16..20].copy_from_slice(b"MOBI");
    h[20..24].copy_from_slice(&232u32.to_be_bytes());
    h[28..32].copy_from_slice(&1252u32.to_be_bytes());
    h[39] = 6;
    data.extend_from_slice(html);
    std::fs::write(&path, &data).unwrap();
    let book = ebook::Ebook::open(&path, "mobi").unwrap();
    assert_eq!(book.count(), 2);
    assert_eq!(book.text(), "Café & tea\n\n“Second”");
    assert!(cover(&path, "mobi").is_none());
    assert!(super::cover(&path, "mobi").unwrap().isValid());
    for (offset, value) in [(39, 8), (1, 0x48), (13, 1)] {
        let mut invalid = data.clone();
        invalid[96 + offset] = value;
        std::fs::write(&path, invalid).unwrap();
        assert!(super::count(&path, "mobi").is_err());
    }
}
