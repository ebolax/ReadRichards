//! Stream macOS libarchive entries. Archive paths are sort keys only, never disk paths.
use crate::i18n::t;
use objc2::{
    AnyThread,
    rc::{Retained, autoreleasepool},
};
use objc2_app_kit::NSImage;
use objc2_foundation::{NSData, NSSize, NSString, NSStringCompareOptions as Compare};
use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    fs::File,
    io::Write,
    os::unix::fs::FileExt,
    path::Path,
    ptr,
};

#[link(name = "archive")]
unsafe extern "C" {
    fn archive_read_new() -> *mut c_void;
    fn archive_read_support_format_zip(a: *mut c_void) -> c_int;
    fn archive_read_support_format_rar(a: *mut c_void) -> c_int;
    fn archive_read_support_format_rar5(a: *mut c_void) -> c_int;
    fn archive_read_support_format_7zip(a: *mut c_void) -> c_int;
    fn archive_read_set_format_option(
        a: *mut c_void,
        module: *const c_char,
        option: *const c_char,
        value: *const c_char,
    ) -> c_int;
    fn archive_read_open_filename(a: *mut c_void, path: *const c_char, block: usize) -> c_int;
    fn archive_read_next_header(a: *mut c_void, entry: *mut *mut c_void) -> c_int;
    fn archive_entry_pathname(entry: *mut c_void) -> *const c_char;
    fn archive_entry_filetype(entry: *mut c_void) -> u16;
    fn archive_entry_is_encrypted(entry: *mut c_void) -> c_int;
    fn archive_entry_size(entry: *mut c_void) -> i64;
    fn archive_read_data(a: *mut c_void, data: *mut u8, len: usize) -> isize;
    fn archive_read_free(a: *mut c_void) -> c_int;
}

struct Archive(*mut c_void);
impl Drop for Archive {
    fn drop(&mut self) {
        // SAFETY: This is the sole owner of a non-null archive_read_new handle.
        unsafe {
            archive_read_free(self.0);
        }
    }
}

pub(super) struct Page {
    name: Retained<NSString>,
    pub size: NSSize,
    offset: u64,
    length: usize,
}

pub(super) struct Book {
    pub pages: Vec<Page>,
    // A single anonymous file avoids retaining all image data or repeatedly
    // decompressing a solid archive when navigating backwards.
    data: File,
}

pub(super) fn image(bytes: &[u8]) -> Option<Retained<NSImage>> {
    // Only pass raster data to AppKit, even for a misleading file extension.
    if ![
        &b"\xff\xd8\xff"[..],
        b"\x89PNG\r\n\x1a\n",
        b"GIF87a",
        b"GIF89a",
        b"BM",
        b"II*\0",
        b"MM\0*",
    ]
    .iter()
    .any(|sig| bytes.starts_with(sig))
        && !(bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"))
    {
        return None;
    }
    NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(bytes))
}

fn page_name(path: &str) -> bool {
    !path
        .split(['/', '\\'])
        .any(|part| (part.starts_with('.') && part != ".") || part == "__MACOSX")
        && path.rsplit_once('.').is_some_and(|(_, ext)| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "jpg" | "jpeg" | "png" | "webp" | "gif" | "bmp" | "tif" | "tiff"
            )
        })
}

impl Book {
    pub fn image(&self, index: usize) -> Option<Retained<NSImage>> {
        let page = &self.pages[index];
        let mut bytes = vec![0; page.length];
        self.data.read_exact_at(&mut bytes, page.offset).ok()?;
        image(&bytes)
    }

    pub fn open(path: &Path, format: &str) -> Result<Self, &'static str> {
        let mut data = tempfile::tempfile().map_err(|_| t("error.scratch"))?;
        let pages = scan(path, format, Output::Pages(&mut data))?;
        Ok(Self { pages, data })
    }
}

pub(crate) fn count(path: &Path, format: &str) -> Result<usize, &'static str> {
    Ok(scan(path, format, Output::Count)?.len())
}

enum Output<'a> {
    Count,
    Pages(&'a mut File),
    Cover(&'a mut Vec<u8>),
}

pub(super) fn first_image(path: &Path, format: &str) -> Option<Retained<NSImage>> {
    let mut bytes = Vec::new();
    scan(path, format, Output::Cover(&mut bytes)).ok()?;
    image(&bytes)
}

fn order(a: &NSString, b: &NSString) -> std::cmp::Ordering {
    a.compare_options(b, Compare::NumericSearch | Compare::CaseInsensitiveSearch)
        .into()
}

fn scan(path: &Path, format: &str, mut output: Output<'_>) -> Result<Vec<Page>, &'static str> {
    let invalid = t("error.archive");
    if !path.is_file() {
        return Err(invalid);
    }
    let path = CString::new(path.as_os_str().as_encoded_bytes()).map_err(|_| invalid)?;
    let mut pages: Vec<Page> = Vec::new();
    let mut offset = 0;
    // SAFETY: The handle lives throughout the scan. Entry and C string pointers
    // are borrowed only until the next header. Reads use bounded writable slices.
    unsafe {
        let raw = archive_read_new();
        if raw.is_null() {
            return Err(invalid);
        }
        let archive = Archive(raw);
        let a = archive.0;
        match format {
            "cbz" => {
                archive_read_support_format_zip(a);
                // Do not merge AppleDouble sidecars into the image entries.
                archive_read_set_format_option(
                    a,
                    c"zip".as_ptr(),
                    c"mac-ext".as_ptr(),
                    ptr::null(),
                );
            }
            "cbr" => {
                archive_read_support_format_rar(a);
                archive_read_support_format_rar5(a);
            }
            "cb7" => {
                archive_read_support_format_7zip(a);
            }
            _ => return Err(invalid),
        }
        if archive_read_open_filename(a, path.as_ptr(), 65536) != 0 {
            return Err(invalid);
        }
        let mut entry = ptr::null_mut();
        let mut bytes = Vec::new();
        loop {
            match archive_read_next_header(a, &mut entry) {
                1 => break, // ARCHIVE_EOF
                0 if !entry.is_null() => {}
                _ => return Err(invalid),
            }
            if archive_entry_is_encrypted(entry) != 0 {
                return Err(t("error.password"));
            }
            if archive_entry_filetype(entry) != 0o100000 {
                continue;
            }
            let name = archive_entry_pathname(entry);
            if name.is_null() {
                return Err(invalid);
            }
            let name = CStr::from_ptr(name).to_string_lossy();
            if !page_name(&name) {
                continue;
            }
            let name = NSString::from_str(&name.replace('\\', "/"));
            // Headers suffice for entries following the best cover candidate.
            if matches!(output, Output::Cover(_))
                && pages
                    .first()
                    .is_some_and(|first| !order(&name, &first.name).is_lt())
            {
                continue;
            }
            let length = archive_entry_size(entry);
            if !(0..=64 * 1024 * 1024).contains(&length)
                || offset + length as u64 > 2 * 1024 * 1024 * 1024
                || pages.len() >= 10000
            {
                return Err(t("error.limit"));
            }
            let length = length as usize;
            bytes.resize(length, 0);
            let mut rest = &mut bytes[..];
            while !rest.is_empty() {
                let n = archive_read_data(a, rest.as_mut_ptr(), rest.len());
                if n <= 0 {
                    return Err(invalid);
                }
                rest = &mut rest[n as usize..];
            }
            let mut extra = 0;
            if archive_read_data(a, &mut extra, 1) != 0 {
                return Err(invalid);
            }
            let size = autoreleasepool(|_| {
                let img = image(&bytes)?;
                let rep = img.representations().firstObject()?;
                let (w, h) = (rep.pixelsWide(), rep.pixelsHigh());
                (w > 0 && h > 0 && w.saturating_mul(h) <= 64_000_000 && img.isValid())
                    .then(|| img.size())
            })
            .ok_or(invalid)?;
            if !(size.width > 0. && size.height > 0.) {
                return Err(invalid);
            }
            match &mut output {
                Output::Pages(file) => file.write_all(&bytes).map_err(|_| t("error.scratch"))?,
                Output::Cover(cover) => {
                    pages.clear();
                    std::mem::swap(*cover, &mut bytes);
                }
                Output::Count => {}
            }
            pages.push(Page {
                name,
                size,
                offset,
                length,
            });
            offset += length as u64;
        }
    }
    if pages.is_empty() {
        return Err(t("error.empty"));
    }
    if matches!(output, Output::Pages(_)) {
        pages.sort_by(|a, b| order(&a.name, &b.name));
    }
    Ok(pages)
}
