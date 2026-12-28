//! AppKit storage is independent of the executable name and bundle identifier.
use crate::reader::layout::Preferences;
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::{
    cell::Cell,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    rc::Rc,
    time::Duration,
};
use tempfile::NamedTempFile;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Default, Serialize, Deserialize)]
struct Settings {
    window: Option<Frame>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_document: Option<PathBuf>,
    #[serde(flatten)]
    extra: serde_json::Map<String, serde_json::Value>,
}

pub struct Storage {
    settings: PathBuf,
    db: Connection,
}

impl Storage {
    #[cfg(not(test))]
    pub fn for_user() -> Result<Self> {
        let home = std::env::home_dir().context("Missing user home directory")?;
        Self::open(&home.join("Library/Application Support/org.ebolax.readrichards"))
    }

    pub fn open(dir: &Path) -> Result<Self> {
        fs::create_dir_all(dir)?;
        let db = Connection::open(dir.join("library.sqlite3"))?;
        db.busy_timeout(Duration::from_millis(500))?;
        db.pragma_update(None, "foreign_keys", true)?;
        let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        ensure!(version <= 1, "Unsupported library schema {version}");
        if version == 0 {
            db.execute_batch(
                "
                BEGIN IMMEDIATE;
                CREATE TABLE IF NOT EXISTS documents (
                    id INTEGER PRIMARY KEY,
                    path TEXT NOT NULL UNIQUE,
                    page_count INTEGER NOT NULL CHECK(page_count > 0),
                    last_opened_at TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS reading_progress (
                    document_id INTEGER PRIMARY KEY REFERENCES documents(id) ON DELETE CASCADE,
                    page INTEGER NOT NULL CHECK(page > 0),
                    updated_at TEXT NOT NULL
                );
                PRAGMA user_version = 1;
                COMMIT;
            ",
            )?;
        }
        Ok(Self {
            settings: dir.join("settings.json"),
            db,
        })
    }

    fn settings(&self) -> Result<Settings> {
        match fs::read(&self.settings) {
            Ok(bytes) => serde_json::from_slice(&bytes).context("Invalid settings.json"),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Settings::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn frame(&self) -> Result<Option<Frame>> {
        Ok(self.settings()?.window)
    }

    pub fn save_frame(&self, frame: Frame) -> Result<()> {
        let mut settings = self.settings()?;
        if settings.window == Some(frame) {
            return Ok(());
        }
        settings.window = Some(frame);
        self.write_settings(&settings)
    }

    pub fn last_directory(&self) -> Result<Option<PathBuf>> {
        Ok(self.settings()?.last_document.and_then(|mut path| {
            path.pop();
            (path.is_absolute() && path.is_dir()).then_some(path)
        }))
    }

    pub fn save_last_document(&self, path: &Path) -> Result<()> {
        let mut settings = self.settings()?;
        if settings.last_document.as_deref() != Some(path) {
            settings.last_document = Some(path.to_owned());
            self.write_settings(&settings)?;
        }
        Ok(())
    }

    pub fn reader_preferences(&self) -> Result<Preferences> {
        let Some(mut reader) = self.settings()?.extra.remove("reader") else {
            return Ok(Preferences::default());
        };
        // The former Webtoon mode always hid gaps, regardless of the saved switch.
        if reader.get("mode").and_then(|value| value.as_str()) == Some("Webtoon") {
            reader["mode"] = "Continuous".into();
            reader["spacing"] = false.into();
        }
        let mut prefs: Preferences = serde_json::from_value(reader)?;
        prefs.zoom = prefs.zoom.clamp(25, 500);
        prefs.gap = prefs.gap.min(64);
        Ok(prefs)
    }

    pub fn save_reader(&self, prefs: Preferences) -> Result<()> {
        let mut settings = self.settings()?;
        let reader = settings
            .extra
            .entry("reader")
            .or_insert_with(|| serde_json::json!({}));
        let map = reader
            .as_object_mut()
            .context("Invalid reader preferences")?;
        map.extend(serde_json::to_value(prefs)?.as_object().unwrap().clone());
        self.write_settings(&settings)
    }

    fn write_settings(&self, settings: &Settings) -> Result<()> {
        let mut file = NamedTempFile::new_in(self.settings.parent().unwrap())?;
        serde_json::to_writer_pretty(&mut file, &settings)?;
        file.persist(&self.settings)?;
        Ok(())
    }

    pub fn open_document(self: &Rc<Self>, path: &Path, pages: usize) -> Result<Progress> {
        let path = path.to_str().context("Document path is not UTF-8")?;
        let tx = self.db.unchecked_transaction()?;
        let id: i64 = tx.query_row(
            "INSERT INTO documents(path, page_count, last_opened_at) VALUES (?1, ?2, CURRENT_TIMESTAMP)
             ON CONFLICT(path) DO UPDATE SET page_count=excluded.page_count, last_opened_at=excluded.last_opened_at
             RETURNING id", params![path,pages], |r| r.get(0))?;
        let page: usize = tx.query_row(
            "INSERT INTO reading_progress(document_id, page, updated_at) VALUES (?1, 1, CURRENT_TIMESTAMP)
             ON CONFLICT(document_id) DO UPDATE SET page=min(page, ?2)
             RETURNING page", params![id,pages], |r| r.get(0))?;
        tx.commit()?;
        Ok(Progress {
            store: self.clone(),
            id,
            page: Cell::new(page),
        })
    }
}

pub struct Progress {
    store: Rc<Storage>,
    id: i64,
    page: Cell<usize>,
}

impl Progress {
    pub fn page(&self) -> usize {
        self.page.get()
    }

    pub fn save(&self, page: usize) -> Result<()> {
        if page != self.page.get() {
            self.store.db.execute(
                "UPDATE reading_progress SET page=?1, updated_at=CURRENT_TIMESTAMP WHERE document_id=?2",
                params![page, self.id])?;
            self.page.set(page);
        }
        Ok(())
    }
}

#[cfg(test)]
impl Storage {
    pub fn check_saved(&self, expected_page: usize) {
        let dir = self.settings.parent().unwrap();
        let reopened = Rc::new(Self::open(dir).unwrap());
        assert_eq!(
            reopened.frame().unwrap(),
            Some(self.frame().unwrap().unwrap())
        );
        let (count, page): (usize, usize) = reopened.db.query_row(
            "SELECT count(*), max(page) FROM documents JOIN reading_progress ON documents.id=document_id",
            [], |row| Ok((row.get(0)?, row.get(1)?))).unwrap();
        assert_eq!((count, page), (1, expected_page));
    }

    pub fn check_storage() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp
            .path()
            .join("Application Support/org.ebolax.readrichards");
        let store = Rc::new(Self::open(&root)?);
        let frame = Frame {
            x: 20.,
            y: 40.,
            width: 820.,
            height: 540.,
        };
        fs::write(&store.settings, r#"{"future":true,"reader":{"extra":5}}"#)?;
        let prefs = Preferences {
            zoom: 175,
            trim: true,
            ..Default::default()
        };
        assert_eq!(store.last_directory()?, None);
        let folder = tmp.path().join("Örnek Kitaplar");
        fs::create_dir(&folder)?;
        let last = folder.join("Sample document.pdf");
        store.save_last_document(&last)?;
        store.save_reader(prefs)?;
        store.save_frame(frame)?;
        assert_eq!(store.settings()?.extra["reader"]["extra"], 5);
        assert_eq!(store.settings()?.extra["future"], true);
        let path = Path::new("/library/document.pdf");
        store.open_document(path, 5)?.save(4)?;
        drop(store);
        let store = Rc::new(Self::open(&root)?);
        assert_eq!(store.settings()?.last_document.as_ref(), Some(&last));
        assert_eq!(store.last_directory()?.as_ref(), Some(&folder));
        fs::remove_dir(&folder)?;
        assert_eq!(store.last_directory()?, None);
        assert_eq!(store.frame()?, Some(frame));
        assert_eq!(store.reader_preferences()?, prefs);
        assert_eq!(store.open_document(path, 5)?.page(), 4);
        assert_eq!(store.open_document(path, 2)?.page(), 2);
        store.check_saved(2);
        assert_eq!(
            store
                .open_document(Path::new("/other/document.pdf"), 5)?
                .page(),
            1
        );
        fs::write(
            &store.settings,
            r#"{"reader":{"mode":"Webtoon","spacing":true,"zoom":150,"extra":7}}"#,
        )?;
        let migrated = store.reader_preferences()?;
        assert_eq!(
            migrated,
            Preferences {
                spacing: false,
                zoom: 150,
                ..Default::default()
            }
        );
        store.save_reader(migrated)?;
        let saved = store.settings()?;
        assert_eq!(saved.extra["reader"]["mode"], "Continuous");
        assert_eq!(saved.extra["reader"]["extra"], 7);
        fs::write(&store.settings, "{invalid")?;
        assert!(store.save_frame(frame).is_err());
        assert!(store.save_reader(prefs).is_err());
        assert!(store.save_last_document(&last).is_err());
        assert_eq!(fs::read_to_string(&store.settings)?, "{invalid");
        Ok(())
    }
}
