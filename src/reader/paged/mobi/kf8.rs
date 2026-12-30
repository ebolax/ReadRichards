//! Reconstruct Kindle Format 8 XHTML from the primary flow and SKEL/FRAG indexes.
use super::{Book, short, word};

pub(super) fn resource(uri: &str) -> Option<usize> {
    let id = uri.strip_prefix("kindle:embed:")?.split('?').next()?;
    u32::from_str_radix(id, 32)
        .ok()?
        .checked_sub(1)
        .map(|n| n as usize)
}

// INDX integers are big-endian base 128, with the high bit marking the final byte.
fn number(data: &mut &[u8]) -> Option<usize> {
    let mut value = 0u32;
    for _ in 0..5 {
        let (byte, rest) = data.split_first()?;
        *data = rest;
        value = value.checked_mul(128)? | u32::from(byte & 127);
        if byte & 128 != 0 {
            return Some(value as usize);
        }
    }
    None
}

struct Entry<'a> {
    label: &'a [u8],
    fragments: usize,
    offset: usize,
    length: usize,
}

fn entry<'a>(data: &'a [u8], descriptors: &[u8]) -> Option<Entry<'a>> {
    let label_end = 1 + usize::from(*data.first()?);
    let control = *data.get(label_end)?;
    let mut values = data.get(label_end + 1..)?;
    let mut fragments = 0;
    let mut span = None;
    // Both KF8 indexes use one control byte. Each TAGX descriptor identifies
    // the tag, tuple width, bit mask and end of the control group.
    for &[tag, width, mask, end] in descriptors.as_chunks::<4>().0 {
        if end != 0 {
            break;
        }
        if mask == 0 || control & mask == 0 {
            continue;
        }
        let count = (control & mask) >> mask.trailing_zeros();
        if count > 1 && control & mask == mask {
            return None;
        }
        for _ in 0..count {
            match (tag, width) {
                (1, 1) => fragments = number(&mut values)?,
                (6, 2) => span = Some((number(&mut values)?, number(&mut values)?)),
                _ => {
                    for _ in 0..width {
                        number(&mut values)?;
                    }
                }
            }
        }
    }
    let (offset, length) = span?;
    Some(Entry {
        label: data.get(1..label_end)?,
        fragments,
        offset,
        length,
    })
}

fn index(book: &Book, position: usize) -> Option<Vec<Entry<'_>>> {
    let meta = book.record(position)?;
    if meta.get(..4)? != b"INDX" {
        return None;
    }
    let tag = meta.get(word(meta, 4)?..)?;
    if tag.get(..4)? != b"TAGX" || word(tag, 8)? != 1 {
        return None;
    }
    let descriptors = tag.get(12..word(tag, 4)?)?;
    if descriptors.len() > 128 || !descriptors.len().is_multiple_of(4) {
        return None;
    }
    let mut entries = Vec::new();
    for i in 1..=word(meta, 24)? {
        let data = book.record(position + i)?;
        let table = word(data, 20)?;
        let count = word(data, 24)?;
        if data.get(..4)? != b"INDX"
            || data.get(table..table + 4)? != b"IDXT"
            || entries.len() + count > 100_000
        {
            return None;
        }
        for j in 0..count {
            let start = short(data, table + 4 + j * 2)?;
            let end = if j + 1 == count {
                table
            } else {
                short(data, table + 6 + j * 2)?
            };
            if end > table {
                return None;
            }
            entries.push(entry(data.get(start..end)?, descriptors)?);
        }
    }
    Some(entries)
}

pub(super) fn reconstruct(book: &Book, raw: &[u8]) -> Option<String> {
    let header = book.record(0)?;
    // Only flow zero contains book markup. Other flows may contain CSS or SVG.
    let flow = if word(header, 196)? > 1 {
        let fdst = book.record(word(header, 192)?)?;
        if fdst.get(..4)? != b"FDST" || word(fdst, 12)? != 0 {
            return None;
        }
        raw.get(..word(fdst, 16)?)?
    } else {
        raw
    };
    let skeletons = index(book, word(header, 252)?)?;
    let mut fragments = index(book, word(header, 248)?)?.into_iter();
    let mut result = Vec::with_capacity(flow.len());
    let mut cursor = 0;
    for skeleton in skeletons {
        if skeleton.offset != cursor {
            return None;
        }
        let end = cursor + skeleton.length;
        let mut remaining = flow.get(cursor..end)?;
        cursor = end;
        for _ in 0..skeleton.fragments {
            let fragment = fragments.next()?;
            // Labels are absolute byte positions in the reconstructed stream.
            // Copy forward so large chapters never require repeated insertions.
            let at = std::str::from_utf8(fragment.label)
                .ok()?
                .parse::<u32>()
                .ok()? as usize;
            let (prefix, tail) = remaining.split_at_checked(at.checked_sub(result.len())?)?;
            remaining = tail;
            result.extend_from_slice(prefix);
            if fragment.offset != cursor - end {
                return None;
            }
            result.extend_from_slice(flow.get(cursor..cursor + fragment.length)?);
            cursor += fragment.length;
        }
        result.extend_from_slice(remaining);
    }
    if fragments.next().is_some() || cursor != flow.len() {
        return None;
    }
    String::from_utf8(result).ok()
}

#[cfg(test)]
pub(super) fn check_book(root: &std::path::Path) {
    use super::{Block, ebook, import};
    let path = root.join("Alice.azw3");
    std::fs::copy("samples/sample.azw3", &path).unwrap();
    let mut book = Book::open(&path, "azw3").unwrap();
    let html = book.markup().unwrap();
    assert_eq!(html.matches("<body").count(), 14);
    assert!(html.find("Down the Rabbit-Hole").unwrap() < html.find("Alice's Evidence").unwrap());
    assert!(!html.contains("@font-face"));
    assert_eq!(resource("kindle:embed:000E?mime=image/gif"), Some(13));
    assert!(resource("kindle:embed:0000").is_none());
    let blocks = import(&path, "azw3", ebook::PAPER).unwrap();
    assert!(blocks.iter().any(|b| matches!(b, Block::Picture(..))));
    assert_eq!(
        blocks
            .iter()
            .filter(|b| matches!(b, Block::PageBreak))
            .count(),
        13
    );
    assert!(Book::open(&path, "mobi").is_none());
    let header = book.offsets[0];
    book.data[header + 13] = 1;
    std::fs::write(&path, &book.data).unwrap();
    assert!(Book::open(&path, "azw3").is_none());
    book.data[header + 13] = 0;
    let first_index = word(book.record(0).unwrap(), 248).unwrap() + 1;
    let table = word(book.record(first_index).unwrap(), 20).unwrap();
    let at = book.offsets[first_index] + table + 4;
    book.data[at..at + 2].fill(0xff);
    assert!(book.markup().is_none());
}
