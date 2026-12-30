//! AppKit storage is independent of the executable name and bundle identifier.
use crate::i18n::{Language, t, text};
use crate::{fonts::Typeface, reader::layout::Preferences, settings::Theme};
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

#[derive(Debug)]
pub struct Entry {
    pub id: i64,
    pub path: PathBuf,
    pub page: usize,
    pub pages: usize,
    pub last_opened: Option<String>,
    pub favorite: bool,
    pub hidden: bool,
}

pub struct Storage {
    settings: PathBuf,
    db: Connection,
}

impl Storage {
    #[cfg(not(test))]
    pub fn for_user() -> Result<Self> {
        let home = std::env::home_dir().context(t("error.home"))?;
        Self::open(&home.join("Library/Application Support/org.ebolax.readrichards"))
    }

    pub fn open(dir: &Path) -> Result<Self> {
        fs::create_dir_all(dir)?;
        let db = Connection::open(dir.join("library.sqlite3"))?;
        db.busy_timeout(Duration::from_millis(500))?;
        db.pragma_update(None, "foreign_keys", true)?;
        let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        ensure!(
            version <= 1,
            text("error.schema", &[("version", version.to_string())])
        );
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
        // Additive extension for existing version 1 libraries.
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS library_flags (
            document_id INTEGER PRIMARY KEY REFERENCES documents(id) ON DELETE CASCADE,
            favorite INTEGER NOT NULL DEFAULT 0,
            hidden INTEGER NOT NULL DEFAULT 0
        )",
        )?;
        Ok(Self {
            settings: dir.join("settings.json"),
            db,
        })
    }

    pub fn cover_dir(&self) -> PathBuf {
        self.settings.with_file_name("Covers")
    }

    pub fn entries(&self) -> Result<Vec<Entry>> {
        let mut query = self.db.prepare(
            "SELECT d.id, d.path, coalesce(p.page,1), d.page_count,
                    datetime(d.last_opened_at,'localtime'), coalesce(f.favorite,0), coalesce(f.hidden,0)
             FROM documents d LEFT JOIN reading_progress p ON p.document_id=d.id
             LEFT JOIN library_flags f ON f.document_id=d.id
             ORDER BY d.last_opened_at DESC, d.id DESC")?;
        Ok(query
            .query_map([], |r| {
                Ok(Entry {
                    id: r.get(0)?,
                    path: PathBuf::from(r.get::<_, String>(1)?),
                    page: r.get(2)?,
                    pages: r.get(3)?,
                    last_opened: r.get(4)?,
                    favorite: r.get(5)?,
                    hidden: r.get(6)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_documents(&self, documents: &[(PathBuf, usize)]) -> Result<usize> {
        let tx = self.db.unchecked_transaction()?;
        let mut added = 0;
        {
            // Version 1 requires a non-null timestamp. Empty means never opened.
            // Only Reader creates reading_progress or updates existing records.
            let mut insert = tx.prepare(
                "INSERT INTO documents(path,page_count,last_opened_at)
                VALUES (?1,?2,'') ON CONFLICT(path) DO NOTHING",
            )?;
            for (path, pages) in documents {
                let path = path.to_str().context(t("error.path"))?;
                added += insert.execute(params![path, pages])?;
            }
        }
        tx.commit()?;
        Ok(added)
    }

    pub fn clear_library(&self) -> Result<()> {
        // The same atomic delete cascades to reading progress and library flags.
        self.db.execute("DELETE FROM documents", [])?;
        Ok(())
    }

    pub fn remove_document(&self, id: i64, path: &Path) -> Result<()> {
        // Foreign keys remove progress and flags in the same statement.
        let path = path.to_str().context(t("error.path"))?;
        self.db.execute(
            "DELETE FROM documents WHERE id=?1 AND path=?2",
            params![id, path],
        )?;
        Ok(())
    }

    pub fn save_flags(&self, id: i64, favorite: bool, hidden: bool) -> Result<()> {
        self.db.execute("INSERT INTO library_flags(document_id,favorite,hidden) VALUES (?1,?2,?3)
            ON CONFLICT(document_id) DO UPDATE SET favorite=excluded.favorite,hidden=excluded.hidden",
            params![id,favorite,hidden])?;
        Ok(())
    }

    fn settings(&self) -> Result<Settings> {
        match fs::read(&self.settings) {
            Ok(bytes) => serde_json::from_slice(&bytes).context(t("error.json")),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Settings::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn language(&self) -> Result<Language> {
        Ok(self
            .settings()?
            .extra
            .remove("language")
            .and_then(|value| serde_json::from_value(value).ok())
            .unwrap_or_default())
    }

    pub fn save_language(&self, language: Language) -> Result<()> {
        let mut settings = self.settings()?;
        settings
            .extra
            .insert("language".into(), serde_json::to_value(language)?);
        self.write_settings(&settings)
    }

    pub fn typeface(&self) -> Result<Typeface> {
        Ok(self
            .settings()?
            .extra
            .remove("font")
            .and_then(|value| serde_json::from_value(value).ok())
            .unwrap_or_default())
    }

    pub fn save_typeface(&self, font: Typeface) -> Result<()> {
        let mut settings = self.settings()?;
        settings
            .extra
            .insert("font".into(), serde_json::to_value(font)?);
        self.write_settings(&settings)
    }

    pub fn theme(&self) -> Result<Theme> {
        Ok(self
            .settings()?
            .extra
            .remove("theme")
            .and_then(|value| serde_json::from_value(value).ok())
            .unwrap_or_default())
    }

    pub fn save_theme(&self, theme: Theme) -> Result<()> {
        let mut settings = self.settings()?;
        settings
            .extra
            .insert("theme".into(), serde_json::to_value(theme)?);
        self.write_settings(&settings)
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
        let map = reader.as_object_mut().context(t("error.preferences"))?;
        map.extend(serde_json::to_value(prefs)?.as_object().unwrap().clone());
        self.write_settings(&settings)
    }

    fn write_settings(&self, settings: &Settings) -> Result<()> {
        let mut file = NamedTempFile::new_in(self.settings.parent().unwrap())?;
        serde_json::to_writer_pretty(&mut file, &settings)?;
        file.persist(&self.settings)?;
        Ok(())
    }

    pub fn contains_document(&self, path: &Path) -> Result<bool> {
        let path = path.to_str().context(t("error.path"))?;
        Ok(self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM documents WHERE path=?1)",
            [path],
            |row| row.get(0),
        )?)
    }

    pub fn open_document(self: &Rc<Self>, path: &Path, pages: usize) -> Result<Progress> {
        self.open_document_at(path, pages, None)
    }

    // An explicit page registers the active Reader without resetting its position.
    pub fn open_document_at(
        self: &Rc<Self>,
        path: &Path,
        pages: usize,
        current: Option<usize>,
    ) -> Result<Progress> {
        let path = path.to_str().context(t("error.path"))?;
        let tx = self.db.unchecked_transaction()?;
        let id: i64 = tx.query_row(
            "INSERT INTO documents(path, page_count, last_opened_at) VALUES (?1, ?2, strftime('%Y-%m-%d %H:%M:%f','now'))
             ON CONFLICT(path) DO UPDATE SET page_count=excluded.page_count, last_opened_at=excluded.last_opened_at
             RETURNING id", params![path,pages], |r| r.get(0))?;
        let page: usize = tx.query_row(
            "INSERT INTO reading_progress(document_id, page, updated_at) VALUES (?1, coalesce(?3, 1), CURRENT_TIMESTAMP)
             ON CONFLICT(document_id) DO UPDATE SET page=coalesce(?3, min(page, ?2))
             RETURNING page", params![id,pages,current], |r| r.get(0))?;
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
        assert_eq!(store.language()?, Language::En);
        store.save_language(Language::Tr)?;
        assert_eq!(store.theme()?, Theme::System);
        assert_eq!(store.typeface()?, Typeface::System);
        store.save_typeface(Typeface::Manrope)?;
        store.save_theme(Theme::Light)?;
        store.save_last_document(&last)?;
        store.save_reader(prefs)?;
        store.save_frame(frame)?;
        assert_eq!(store.settings()?.extra["reader"]["extra"], 5);
        assert_eq!(store.settings()?.extra["future"], true);
        assert_eq!(Self::open(&root)?.language()?, Language::Tr);
        assert_eq!(Self::open(&root)?.theme()?, Theme::Light);
        assert_eq!(Self::open(&root)?.typeface()?, Typeface::Manrope);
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
        let entries = store.entries()?;
        assert_eq!(entries.len(), 2);
        let id = entries.iter().find(|e| e.path == path).unwrap().id;
        store.save_flags(id, true, true)?;
        assert_eq!(store.add_documents(&[(path.to_owned(), 15)])?, 0);
        let original = entries.iter().find(|e| e.id == id).unwrap();
        let entries = Self::open(&root)?.entries()?;
        assert!(entries.iter().any(|e| e.id == id
            && e.favorite
            && e.hidden
            && e.page == 2
            && e.pages == 2
            && e.last_opened == original.last_opened));
        assert!(
            entries
                .iter()
                .any(|e| e.id != id && !e.favorite && !e.hidden && e.page == 1)
        );
        store.remove_document(id, Path::new("/other/document.pdf"))?;
        assert_eq!(store.entries()?.len(), 2);
        store.remove_document(id, path)?;
        let remaining = Self::open(&root)?.entries()?;
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].path, Path::new("/other/document.pdf"));
        assert_eq!(store.open_document(path, 5)?.page(), 1);
        assert!(store.entries()?.iter().all(|e| !e.favorite && !e.hidden));
        store.save_flags(store.entries()?[0].id, true, true)?;
        let settings = fs::read(&store.settings)?;
        store.clear_library()?;
        let reopened = Self::open(&root)?;
        assert!(reopened.entries()?.is_empty());
        let remaining: i64 = reopened.db.query_row(
            "SELECT (SELECT count(*) FROM reading_progress) + (SELECT count(*) FROM library_flags)",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(remaining, 0);
        assert_eq!(fs::read(&store.settings)?, settings);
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
        fs::write(&store.settings, r#"{"reader":{"mode":"Focus","zoom":125}}"#)?;
        let horizontal = store.reader_preferences()?;
        assert_eq!(horizontal.mode, crate::reader::layout::Mode::Horizontal);
        assert_eq!(horizontal.zoom, 125);
        store.save_reader(horizontal)?;
        assert_eq!(store.settings()?.extra["reader"]["mode"], "Horizontal");
        fs::write(&store.settings, "{invalid")?;
        assert!(store.save_frame(frame).is_err());
        assert!(store.save_theme(Theme::Dark).is_err());
        assert!(store.save_language(Language::En).is_err());
        assert!(store.save_typeface(Typeface::System).is_err());
        assert!(store.save_reader(prefs).is_err());
        assert!(store.save_last_document(&last).is_err());
        assert_eq!(fs::read_to_string(&store.settings)?, "{invalid");
        Ok(())
    }
}
