use crate::{
    catalog::Query,
    library::{Book, Library, isbn13},
};
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

pub fn normalize(s: &str) -> String {
    s.nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Entry {
    #[serde(rename = "Titulo", alias = "Título", alias = "title")]
    title: String,
    #[serde(rename = "Autor", alias = "author")]
    author: String,
    #[serde(rename = "Año", alias = "year")]
    year: String,
    #[serde(rename = "Editorial", alias = "publisher")]
    publisher: String,
    #[serde(rename = "ISBN", alias = "isbn")]
    primary: String,
    #[serde(rename = "ISBN2")]
    secondary: String,
    #[serde(rename = "ISBNEjemplar")]
    copy: String,
    #[serde(rename = "ID")]
    id: Option<u64>,
}

pub struct Record {
    title: String,
    text: String,
    pub book: Book,
    pub saved: Option<usize>,
    key: String,
    linked_saved: Option<usize>,
}

fn searchable(b: &Book) -> String {
    normalize(&format!(
        "{} {} {} {} {}",
        b.title,
        b.author,
        b.publisher,
        b.year,
        b.extra_search()
    ))
}

#[derive(Default)]
pub struct Index {
    pub path: PathBuf,
    pub items: Vec<Record>,
}

const BAD: &str = "No se pudo leer el catálogo. Elige un JSON de ABIES con una lista de libros.";

fn config() -> Result<PathBuf, &'static str> {
    let dir = eframe::storage_dir("Mi biblioteca").ok_or(BAD)?;
    fs::create_dir_all(&dir).map_err(|_| BAD)?;
    Ok(dir.join("catalogo-local.json"))
}

impl Index {
    // A JSON row remains independent even if multiple copies share an ISBN.
    // Previously saved copies are folded into that row only while linked.
    pub fn merge(&mut self, library: &Library) {
        self.items.retain(|r| r.saved.is_none());
        for r in &mut self.items {
            r.linked_saved = None;
            r.book.read = library.read_copies.contains(&r.key);
            if let Some(extra) = library.enriched.get(&r.key) {
                r.book.absorb(extra);
                r.text = searchable(&r.book);
            }
        }
        let mut added = Vec::new();
        for (i, b) in library.books.iter().enumerate() {
            if let Some(record) = self.items.iter_mut().find(|r| {
                if b.local_id.is_some() {
                    b.local_id == r.book.local_id && b.same_edition(&r.book)
                } else {
                    !b.isbn.is_empty() && b.isbn == r.book.isbn
                }
            }) {
                record.linked_saved = Some(i);
                if b.read {
                    record.book.read = true;
                }
                continue;
            }
            added.push(Record {
                title: normalize(&b.title),
                text: searchable(b),
                book: b.clone(),
                saved: Some(i),
                key: String::new(),
                linked_saved: None,
            });
        }
        added.append(&mut self.items);
        self.items = added;
    }
    pub fn set_read(&mut self, library: &mut Library, i: usize, read: bool) {
        let r = &mut self.items[i];
        r.book.read = read;
        if let Some(saved) = r.saved {
            library.books[saved].read = read;
        } else {
            if read {
                library.read_copies.insert(r.key.clone());
            } else {
                library.read_copies.remove(&r.key);
            }
            if let Some(saved) = r.linked_saved {
                library.books[saved].read = read;
            }
        }
    }
    /// Keeps catalogue data next to a saved book, without touching the ABIES original.
    pub fn enrich(&mut self, library: &mut Library, i: usize, found: &Book) {
        let r = &mut self.items[i];
        if let Some(saved) = r.saved {
            library.books[saved].absorb(found);
        } else {
            let extra = found.additions(&r.book);
            library
                .enriched
                .entry(r.key.clone())
                .or_default()
                .absorb(&extra);
        }
        r.book.absorb(found);
        r.text = searchable(&r.book);
    }
    pub fn contains(&self, b: &Book) -> bool {
        let title = normalize(&b.title);
        self.items.iter().any(|r| {
            if !b.isbn.is_empty() && !r.book.isbn.is_empty() {
                b.isbn == r.book.isbn
            } else {
                title == r.title && b.same_edition(&r.book)
            }
        })
    }
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn open(path: &Path) -> Result<Self, &'static str> {
        let data = fs::read(path).map_err(
            |_| "No se pudo abrir el JSON de ABIES. Comprueba el archivo y sus permisos.",
        )?;
        let entries: Vec<serde_json::Value> =
            serde_json::from_slice(data.strip_prefix(&[239, 187, 191]).unwrap_or(&data))
                .map_err(|_| BAD)?;
        Self::from_rows(path, entries)
    }
    pub fn from_rows(path: &Path, entries: Vec<serde_json::Value>) -> Result<Self, &'static str> {
        let entries = entries
            .into_iter()
            .map(|value| {
                let entry = Entry::deserialize(&value).map_err(|_| BAD)?;
                Ok((entry, value))
            })
            .collect::<Result<Vec<_>, &str>>()?;
        let items: Vec<_> = entries
            .into_iter()
            .filter(|(e, _)| !e.title.trim().is_empty())
            .enumerate()
            .map(|(i, (e, value))| {
                let isbn = [e.primary, e.copy, e.secondary]
                    .iter()
                    .find_map(|s| isbn13(s).ok())
                    .unwrap_or_default();
                let title = normalize(&e.title);
                let mut book = Book {
                    sources: vec!["ABIES".into()],
                    title: e.title,
                    author: e.author,
                    year: e.year,
                    publisher: e.publisher,
                    local_id: e.id,
                    isbn,
                    ..Book::default()
                };
                if let Some(fields) = value.as_object() {
                    for (key, v) in fields {
                        if !matches!(
                            key.as_str(),
                            "ABIES" | "Titulo" | "Autor" | "ISBN" | "Año" | "Editorial" | "ID"
                        ) {
                            match v {
                                serde_json::Value::String(text) => book.field(key, text),
                                serde_json::Value::Null => (),
                                serde_json::Value::Array(a) if a.is_empty() => (),
                                _ => book.field(key, &v.to_string()),
                            }
                        }
                    }
                }
                book.original = Some(std::sync::Arc::new(value));
                let text = searchable(&book);
                let key = format!(
                    "{}|{:?}|{}|{}",
                    path.display(),
                    book.local_id.unwrap_or(i as u64),
                    title,
                    book.isbn
                );
                Record {
                    title,
                    text,
                    book,
                    saved: None,
                    linked_saved: None,
                    key,
                }
            })
            .collect();
        if items.is_empty() {
            return Err(BAD);
        }
        Ok(Self {
            path: path.to_owned(),
            items,
        })
    }
    pub fn restore() -> Result<Self, &'static str> {
        let file = config()?;
        if !file.exists() {
            return Ok(Self::default());
        }
        let path: PathBuf =
            serde_json::from_slice(&fs::read(file).map_err(|_| BAD)?).map_err(|_| BAD)?;
        Self::open(&path)
    }
    pub fn find(&self, query: &Query) -> Vec<usize> {
        match query {
            Query::Isbn(code) | Query::Spain(code) => self
                .items
                .iter()
                .enumerate()
                .filter(|(_, r)| r.book.isbn == *code)
                .map(|(i, _)| i)
                .collect(),
            Query::Title(text) => {
                let q = normalize(text);
                if q.is_empty() {
                    return Vec::new();
                }
                let mut hits: Vec<_> = self
                    .items
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| q.split_whitespace().all(|word| r.text.contains(word)))
                    .collect();
                hits.sort_by_key(|(_, r)| {
                    (
                        r.title != q,
                        !r.title.starts_with(&q),
                        !r.title.contains(&q),
                    )
                });
                hits.into_iter().map(|(i, _)| i).collect()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn abies_keeps_copies_and_searches_without_accents() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("catalog.json");
        fs::write(&path,r#"[{"ID":1,"Titulo":"El árbol","ISBN":"84=7888=650=8","Autor":"Ana","Notas":"Ignorar"},{"ID":2,"Titulo":"El árbol","ISBN2":"0"},{"ID":3,"Titulo":"Otra obra","ISBN":"mal","ISBN2":"0306406152"}]"#).unwrap();
        let index = Index::open(&path).unwrap();
        assert_eq!(index.len(), 3);
        assert_eq!(index.find(&Query::parse("arbol").unwrap()).len(), 2);
        assert_eq!(index.find(&Query::parse("arbol ana").unwrap()).len(), 1);
        assert_eq!(
            index.items[index.find(&Query::parse("9788478886500").unwrap())[0]]
                .book
                .local_id,
            Some(1)
        );
        assert_eq!(
            index.items[index.find(&Query::parse("9780306406157").unwrap())[0]]
                .book
                .local_id,
            Some(3)
        );
    }

    #[test]
    #[ignore = "Requiere un catálogo de prueba local"]
    fn verify_linked_catalog() {
        let index = Index::restore().unwrap();
        assert!(index.len() > 0);
        let mut with_code = 0;
        let data = fs::read(&index.path).unwrap();
        let original: Vec<serde_json::Value> =
            serde_json::from_slice(data.strip_prefix(&[239, 187, 191]).unwrap_or(&data)).unwrap();
        assert_eq!(original.len(), index.len());
        for (item, value) in index.items.iter().zip(&original) {
            assert_eq!(item.book.original.as_deref(), Some(value));
            assert!(
                index
                    .find(&Query::parse(&item.book.title).unwrap())
                    .iter()
                    .any(|&i| index.items[i].book.local_id == item.book.local_id)
            );
            if !item.book.isbn.is_empty() {
                with_code += 1;
                assert!(
                    index
                        .find(&Query::Isbn(item.book.isbn.clone()))
                        .iter()
                        .any(|&i| index.items[i].book.local_id == item.book.local_id)
                );
            }
        }
        println!(
            "{} registros por título, {} por ISBN",
            index.len(),
            with_code
        );
    }
}
