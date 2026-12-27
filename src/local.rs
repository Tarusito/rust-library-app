use crate::{
    catalog::Query,
    library::{Book, isbn13},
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

struct Record {
    title: String,
    text: String,
    book: Book,
}

#[derive(Default)]
pub struct Index {
    pub path: PathBuf,
    items: Vec<Record>,
}

const BAD: &str = "No se pudo leer el catálogo. Elige un JSON de ABIES con una lista de libros.";

fn config() -> Result<PathBuf, &'static str> {
    let dir = eframe::storage_dir("Mi biblioteca").ok_or(BAD)?;
    fs::create_dir_all(&dir).map_err(|_| BAD)?;
    Ok(dir.join("catalogo-local.json"))
}

impl Index {
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn open(path: &Path) -> Result<Self, &'static str> {
        let data = fs::read(path)
            .map_err(|_| "No se encontró el JSON. Vuelve a vincularlo con «Elegir JSON».")?;
        let entries: Vec<Entry> =
            serde_json::from_slice(data.strip_prefix(&[239, 187, 191]).unwrap_or(&data))
                .map_err(|_| BAD)?;
        let items: Vec<_> = entries
            .into_iter()
            .filter(|e| !e.title.trim().is_empty())
            .map(|e| {
                let isbn = [e.primary, e.copy, e.secondary]
                    .iter()
                    .find_map(|s| isbn13(s).ok())
                    .unwrap_or_default();
                let title = normalize(&e.title);
                let text = format!(
                    "{title} {} {}",
                    normalize(&e.author),
                    normalize(&e.publisher)
                );
                let book = Book {
                    title: e.title,
                    author: e.author,
                    year: e.year,
                    publisher: e.publisher,
                    local_id: e.id,
                    isbn,
                    read: false,
                };
                Record { title, text, book }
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
    pub fn link(path: &Path) -> Result<Self, &'static str> {
        let index = Self::open(path)?;
        fs::write(config()?, serde_json::to_vec(path).map_err(|_| BAD)?)
            .map_err(|_| "No se pudo guardar la ruta del JSON.")?;
        Ok(index)
    }
    pub fn unlink(&mut self) -> Result<(), &'static str> {
        let f = config()?;
        if f.exists() {
            fs::remove_file(f).map_err(|_| "No se pudo desvincular el archivo.")?;
        }
        *self = Self::default();
        Ok(())
    }
    pub fn find(&self, query: &Query) -> Vec<Book> {
        match query {
            Query::Isbn(code) | Query::Spain(code) => self
                .items
                .iter()
                .filter(|r| r.book.isbn == *code)
                .map(|r| r.book.clone())
                .collect(),
            Query::Title(text) => {
                let q = normalize(text);
                if q.is_empty() {
                    return Vec::new();
                }
                let mut hits: Vec<_> = self
                    .items
                    .iter()
                    .filter(|r| q.split_whitespace().all(|word| r.text.contains(word)))
                    .collect();
                hits.sort_by_key(|r| {
                    (
                        r.title != q,
                        !r.title.starts_with(&q),
                        !r.title.contains(&q),
                    )
                });
                hits.into_iter().map(|r| r.book.clone()).collect()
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
            index.find(&Query::parse("9788478886500").unwrap())[0].local_id,
            Some(1)
        );
        assert_eq!(
            index.find(&Query::parse("9780306406157").unwrap())[0].local_id,
            Some(3)
        );
    }

    #[test]
    #[ignore = "Requiere un catálogo de prueba local"]
    fn verify_linked_catalog() {
        let index = Index::restore().unwrap();
        assert!(index.len() > 0);
        let mut with_code = 0;
        for item in &index.items {
            assert!(
                index
                    .find(&Query::parse(&item.book.title).unwrap())
                    .iter()
                    .any(|b| b.local_id == item.book.local_id)
            );
            if !item.book.isbn.is_empty() {
                with_code += 1;
                assert!(
                    index
                        .find(&Query::Isbn(item.book.isbn.clone()))
                        .iter()
                        .any(|b| b.local_id == item.book.local_id)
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
