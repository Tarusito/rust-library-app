use crate::{library::Library, local::Index};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub struct Store {
    db: Connection,
    pub dir: PathBuf,
    pub revision: i64,
}

#[derive(Serialize, Deserialize)]
pub struct Backup {
    format: String,
    pub library: Library,
    pub abies: Vec<serde_json::Value>,
    source: PathBuf,
}

impl Backup {
    pub fn read(path: &Path) -> Result<Self> {
        let backup: Self = serde_json::from_slice(&fs::read(path)?)?;
        if backup.format != "mi-biblioteca/1"
            || backup
                .library
                .books
                .iter()
                .any(|b| b.title.trim().is_empty())
        {
            return Err("Copia no válida".into());
        }
        Ok(backup)
    }
    pub fn unpack(self) -> Result<(Index, Library)> {
        let n = self.abies.len();
        let index = if n == 0 {
            Index::default()
        } else {
            Index::from_rows(&self.source, self.abies)?
        };
        if index.len() != n {
            return Err("Faltan títulos en el JSON".into());
        }
        Ok((index, self.library))
    }
}
pub fn atomic(file: &Path, bytes: &[u8]) -> Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(file.parent().ok_or("Ruta inválida")?)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(file)?;
    Ok(())
}
impl Store {
    pub fn open(dir: PathBuf) -> Result<Self> {
        fs::create_dir_all(dir.join("copias"))?;
        let db = Connection::open(dir.join("biblioteca.sqlite3"))?;
        db.busy_timeout(std::time::Duration::from_secs(3))?;
        db.execute_batch("PRAGMA synchronous=FULL;
            CREATE TABLE IF NOT EXISTS state (id INTEGER PRIMARY KEY CHECK(id=1), revision INTEGER NOT NULL, source TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS abies (seq INTEGER PRIMARY KEY, original TEXT NOT NULL CHECK(json_valid(original)));
            CREATE TABLE IF NOT EXISTS books (seq INTEGER PRIMARY KEY, isbn TEXT NOT NULL, title TEXT NOT NULL, details TEXT NOT NULL CHECK(json_valid(details)));
            CREATE TABLE IF NOT EXISTS read_copies (copy_id TEXT PRIMARY KEY NOT NULL);
            CREATE TABLE IF NOT EXISTS enriched (copy_id TEXT PRIMARY KEY NOT NULL, details TEXT NOT NULL CHECK(json_valid(details)));
            CREATE TABLE IF NOT EXISTS sync (name TEXT PRIMARY KEY, value TEXT NOT NULL);")?;
        let revision = db
            .query_row("SELECT revision FROM state WHERE id=1", [], |row| {
                row.get(0)
            })
            .optional()?
            .unwrap_or(0);
        Ok(Self { db, dir, revision })
    }
    pub fn load(&self) -> Result<(Index, Library)> {
        let tx = self.db.unchecked_transaction()?;
        let source: String =
            tx.query_row("SELECT source FROM state WHERE id=1", [], |row| row.get(0))?;
        let mut library = Library::default();
        for row in tx
            .prepare("SELECT details FROM books ORDER BY seq")?
            .query_map([], |r| r.get::<_, String>(0))?
        {
            library.books.push(serde_json::from_str(&row?)?);
        }
        for row in tx
            .prepare("SELECT copy_id FROM read_copies")?
            .query_map([], |r| r.get(0))?
        {
            library.read_copies.insert(row?);
        }
        for row in tx
            .prepare("SELECT copy_id, details FROM enriched")?
            .query_map([], |r| Ok((r.get(0)?, r.get::<_, String>(1)?)))?
        {
            let (id, details) = row?;
            library.enriched.insert(id, serde_json::from_str(&details)?);
        }
        let mut abies = Vec::new();
        for row in tx
            .prepare("SELECT original FROM abies ORDER BY seq")?
            .query_map([], |r| r.get::<_, String>(0))?
        {
            abies.push(serde_json::from_str(&row?)?);
        }
        tx.commit()?;
        Backup {
            source: source.into(),
            library,
            abies,
            format: "mi-biblioteca/1".into(),
        }
        .unpack()
    }
    pub fn save(&mut self, idx: &Index, library: &Library, replace: bool) -> Result<()> {
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let rev: i64 = tx
            .query_row("SELECT revision FROM state WHERE id=1", [], |r| r.get(0))
            .optional()?
            .unwrap_or(0);
        if rev != self.revision {
            return Err("La biblioteca cambió en otra ventana. Vuelve a abrir la app.".into());
        }
        if replace || rev == 0 {
            tx.execute("DELETE FROM abies", [])?;
            let mut add = tx.prepare("INSERT INTO abies(seq,original) VALUES(?,?)")?;
            for (i, v) in idx
                .items
                .iter()
                .filter_map(|r| r.book.original.as_deref())
                .enumerate()
            {
                add.execute(params![i as i64, serde_json::to_string(v)?])?;
            }
        }
        tx.execute_batch("DELETE FROM books; DELETE FROM read_copies; DELETE FROM enriched;")?;
        for (i, b) in library.books.iter().enumerate() {
            tx.execute(
                "INSERT INTO books VALUES(?,?,?,?)",
                params![i as i64, b.isbn, b.title, serde_json::to_string(b)?],
            )?;
        }
        for id in &library.read_copies {
            tx.execute("INSERT INTO read_copies VALUES(?)", [id])?;
        }
        for (id, extra) in &library.enriched {
            tx.execute(
                "INSERT INTO enriched VALUES(?,?)",
                params![id, serde_json::to_string(extra)?],
            )?;
        }
        tx.execute(
            "INSERT OR REPLACE INTO state VALUES(1,?,?)",
            params![rev + 1, idx.path.to_string_lossy()],
        )?;
        tx.commit()?;
        self.revision = rev + 1;
        Ok(())
    }
    pub fn export(&self, idx: &Index, library: &Library, file: &Path) -> Result<()> {
        #[derive(Serialize)]
        struct Snapshot<'a> {
            format: &'static str,
            source: &'a Path,
            library: &'a Library,
            abies: Vec<&'a serde_json::Value>,
        }
        let snapshot = Snapshot {
            format: "mi-biblioteca/1",
            source: &idx.path,
            library,
            abies: idx
                .items
                .iter()
                .filter_map(|r| r.book.original.as_deref())
                .collect(),
        };
        atomic(file, &serde_json::to_vec(&snapshot)?)
    }
    pub fn backup(&self, idx: &Index, library: &Library, before: bool) -> Result<()> {
        let dir = self.dir.join("copias");
        let now = time::OffsetDateTime::now_utc();
        let name = if before {
            format!("antes-{}.json", now.unix_timestamp_nanos())
        } else {
            format!("diaria-{}.json", now.date())
        };
        self.export(idx, library, &dir.join(name))?;
        let mut files: Vec<_> = fs::read_dir(dir)?
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name().and_then(|v| v.to_str()).is_some_and(|s| {
                    s.starts_with("diaria-")
                        && s.ends_with(".json")
                        && s.len() == 22
                        && s[7..]
                            .bytes()
                            .take(10)
                            .all(|c| c.is_ascii_digit() || c == b'-')
                })
            })
            .collect();
        files.sort();
        for path in files.iter().take(files.len().saturating_sub(30)) {
            fs::remove_file(path)?;
        }
        Ok(())
    }
    pub fn is_current(&self) -> bool {
        self.db
            .query_row("SELECT revision FROM state WHERE id=1", [], |row| {
                row.get::<_, i64>(0)
            })
            .ok()
            == Some(self.revision)
    }
    pub fn sync_value(&self, name: &str) -> Result<Option<String>> {
        Ok(self
            .db
            .query_row("SELECT value FROM sync WHERE name=?", [name], |r| r.get(0))
            .optional()?)
    }
    pub fn put_sync(&self, name: &str, value: &str) -> Result<()> {
        self.db.execute(
            "INSERT OR REPLACE INTO sync VALUES(?,?)",
            params![name, value],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn survives_missing_original_and_round_trips_backup() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("import.json");
        fs::write(
            &file,
            r#"[{"ID":1,"Titulo":"El río","ABIES":{"a":1}},{"ID":2,"Titulo":"El río"}]"#,
        )
        .unwrap();
        let mut index = Index::open(&file).unwrap();
        let mut lib = Library::default();
        index.set_read(&mut lib, 1, true);
        lib.add(crate::library::Book {
            title: "Segundo".into(),
            ..Default::default()
        })
        .unwrap();
        let mut found = index.items[0].book.clone();
        found.field("Sinopsis", "Un río");
        index.enrich(&mut lib, 0, &found);
        index.merge(&lib);
        let mut db = Store::open(dir.path().into()).unwrap();
        db.save(&index, &lib, true).unwrap();
        db.backup(&index, &lib, false).unwrap();
        fs::remove_file(file).unwrap();
        let (mut restored, saved) = db.load().unwrap();
        restored.merge(&saved);
        assert!(restored.items[2].book.read);
        assert_eq!(restored.items[1].book.fields["Sinopsis"], "Un río");
        assert!(
            restored.items[1]
                .book
                .original
                .as_ref()
                .unwrap()
                .get("Sinopsis")
                .is_none()
        );
        assert_eq!(
            restored.items[1].book.original.as_ref().unwrap()["ABIES"]["a"],
            1
        );
        let path = fs::read_dir(dir.path().join("copias"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let (mut back, books) = Backup::read(&path).unwrap().unpack().unwrap();
        back.merge(&books);
        assert_eq!(back.len(), 3);
        assert!(back.items[2].book.read);
        assert_eq!(back.items[1].book.fields["Sinopsis"], "Un río");
        let mut other = Store::open(dir.path().into()).unwrap();
        db.save(&index, &lib, false).unwrap();
        assert!(!other.is_current());
        assert!(other.save(&index, &lib, false).is_err());
    }
}
