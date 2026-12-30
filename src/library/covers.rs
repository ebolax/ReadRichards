//! Only rendered first pages survive a Library view replacement.
use super::Entry;
use objc2::{AnyThread, rc::Retained};
use objc2_app_kit::NSImage;
use objc2_foundation::NSURL;
use std::{collections::VecDeque, fs, os::unix::fs::MetadataExt, path::PathBuf};

const MEMORY_LIMIT: usize = 36;
const DISK_LIMIT: usize = 128;

pub(crate) struct Covers {
    dir: PathBuf,
    images: VecDeque<(String, Retained<NSImage>)>,
    files: Option<VecDeque<String>>,
}

impl Covers {
    pub(crate) fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            images: VecDeque::new(),
            files: None,
        }
    }

    // SQLite can reuse IDs. Also check file identity and nanosecond timestamps.
    pub(super) fn key(item: &Entry) -> Option<String> {
        let m = item.path.metadata().ok()?;
        m.is_file().then(|| {
            // Old EPUB covers were rendered by TextKit.
            let suffix = if item
                .path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("epub"))
            {
                "-epub1"
            } else {
                ""
            };
            format!(
                "cover-{}-{}-{}-{}-{}-{}-{}-{}{suffix}.tiff",
                item.id,
                m.dev(),
                m.ino(),
                m.len(),
                m.mtime() as u64,
                m.mtime_nsec(),
                m.ctime() as u64,
                m.ctime_nsec()
            )
        })
    }

    pub(super) fn get(&mut self, key: &str) -> Option<Retained<NSImage>> {
        let image = if let Some(i) = self.images.iter().position(|(k, _)| k == key) {
            self.images.remove(i)?.1
        } else {
            let url = NSURL::from_file_path(self.dir.join(key))?;
            NSImage::initWithContentsOfURL(NSImage::alloc(), &url).filter(|i| i.isValid())?
        };
        self.remember(key.to_owned(), image.clone());
        Some(image)
    }

    fn remember(&mut self, key: String, image: Retained<NSImage>) {
        self.images.push_front((key, image));
        self.images.truncate(MEMORY_LIMIT);
    }

    // Index disk entries only on the first mutation, never on warm startup.
    fn files(&mut self) -> &mut VecDeque<String> {
        self.files.get_or_insert_with(|| {
            let mut files = Vec::new();
            if let Ok(entries) = fs::read_dir(&self.dir) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if let Some(stamp) = name
                        .strip_prefix("cover-")
                        .and_then(|s| s.strip_suffix(".tiff"))
                        .map(|s| s.strip_suffix("-epub1").unwrap_or(s))
                        && stamp.split('-').count() == 8
                        && stamp.split('-').all(|n| n.parse::<u64>().is_ok())
                    {
                        files.push((entry.metadata().and_then(|m| m.modified()).ok(), name));
                    }
                }
            }
            files.sort_unstable();
            files.into_iter().map(|(_, name)| name).collect()
        })
    }

    pub(super) fn clear(&mut self) {
        self.images.clear();
        let dir = self.dir.clone();
        for name in self.files().drain(..) {
            let _ = fs::remove_file(dir.join(name));
        }
    }

    pub(super) fn remove(&mut self, id: i64) {
        let prefix = format!("cover-{id}-");
        self.images.retain(|(key, _)| !key.starts_with(&prefix));
        let dir = self.dir.clone();
        self.files().retain(|name| {
            if name.starts_with(&prefix) {
                let _ = fs::remove_file(dir.join(name));
                false
            } else {
                true
            }
        });
    }

    pub(super) fn insert(&mut self, id: i64, key: String, image: Retained<NSImage>) {
        self.remove(id);
        self.remember(key.clone(), image.clone());
        // A read-only or full cache must never prevent a cover from appearing.
        if fs::create_dir_all(&self.dir).is_ok()
            && let Some(url) = NSURL::from_file_path(self.dir.join(&key))
            && let Some(data) = image.TIFFRepresentation()
            && data.writeToURL_atomically(&url, true)
        {
            self.files().push_back(key);
            while self.files().len() > DISK_LIMIT {
                if let Some(old) = self.files().pop_front() {
                    let _ = fs::remove_file(self.dir.join(old));
                }
            }
        }
    }
}

#[cfg(test)]
pub(super) fn check_cache(mut entry: Entry, image: Retained<NSImage>) {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("Covers");
    let mut cache = Covers::new(dir.clone());
    entry.path = temp.path().join("fixture.pdf");
    assert!(Covers::key(&entry).is_none());
    fs::write(&entry.path, b"first").unwrap();
    let old = Covers::key(&entry).unwrap();
    cache.insert(entry.id, old.clone(), image.clone());
    fs::write(&entry.path, b"replacement").unwrap();
    let key = Covers::key(&entry).unwrap();
    assert_ne!(key, old);
    assert!(cache.get(&key).is_none());
    cache.insert(entry.id, key.clone(), image.clone());
    assert!(!dir.join(&old).exists());
    fs::write(dir.join(&key), b"invalid").unwrap();
    let mut fresh = Covers::new(dir.clone());
    assert!(fresh.get(&key).is_none());
    fresh.insert(entry.id, key.clone(), image.clone());
    assert!(Covers::new(dir.clone()).get(&key).is_some());

    for id in 1..=DISK_LIMIT {
        let name = format!("cover-{}-0-0-0-0-0-0-0.tiff", entry.id + id as i64);
        fs::write(dir.join(name), []).unwrap();
    }
    let mut full = Covers::new(dir.clone());
    entry.id += DISK_LIMIT as i64 + 1;
    full.insert(entry.id, Covers::key(&entry).unwrap(), image.clone());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), DISK_LIMIT);
    for n in 0..MEMORY_LIMIT {
        full.remember(n.to_string(), image.clone());
    }
    assert_eq!(full.images.len(), MEMORY_LIMIT);
    fs::write(dir.join("unrelated.tiff"), b"keep").unwrap();
    full.clear();
    assert!(full.images.is_empty());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    assert!(dir.join("unrelated.tiff").exists());
}
