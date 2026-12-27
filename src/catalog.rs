use crate::library::{Book, isbn13};
use serde::Deserialize;
use std::{collections::HashMap, time::Duration};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

#[derive(Clone, Debug, PartialEq)]
pub enum Query {
    Title(String),
    Isbn(String),
    Spain(String),
}

impl Query {
    pub fn parse(text: &str) -> Result<Self, &'static str> {
        let text = text.trim();
        if text.is_empty() {
            return Err("Escribe un título o un ISBN.");
        }
        let upper = text.to_ascii_uppercase();
        let labeled = ["ISBN-13", "ISBN-10", "ISBN"]
            .iter()
            .find_map(|prefix| upper.strip_prefix(prefix));
        let numeric = text
            .chars()
            .all(|c| c.is_ascii_digit() || c.is_whitespace() || "-=xX–‑—".contains(c));
        if let Some(value) = labeled {
            isbn13(value.trim_start_matches([' ', ':'])).map(Self::Isbn)
        } else if numeric && text.chars().filter(char::is_ascii_digit).count() >= 9 {
            isbn13(text).map(Self::Isbn)
        } else {
            Ok(Self::Title(text.into()))
        }
    }

    pub fn draft(&self) -> Book {
        match self {
            Self::Title(title) => Book {
                title: title.clone(),
                ..Book::default()
            },
            Self::Isbn(isbn) | Self::Spain(isbn) => Book {
                isbn: isbn.clone(),
                ..Book::default()
            },
        }
    }
}

#[derive(Deserialize)]
struct Search {
    docs: Vec<Work>,
}
#[derive(Deserialize)]
struct Work {
    title: String,
    #[serde(default)]
    author_name: Vec<String>,
    first_publish_year: Option<i32>,
    cover_i: Option<i64>,
    key: Option<String>,
    subtitle: Option<String>,
    edition_count: Option<u32>,
}

#[derive(Deserialize)]
struct Edition {
    title: String,
    #[serde(default)]
    authors: Vec<Author>,
    publish_date: Option<String>,
    #[serde(flatten)]
    fields: std::collections::HashMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
struct Author {
    name: String,
}

fn titles(search: Search) -> Vec<Book> {
    search
        .docs
        .into_iter()
        .filter(|w| !w.title.trim().is_empty())
        .map(|w| {
            let mut book = Book {
                sources: vec!["Open Library".into()],
                cover_id: w
                    .cover_i
                    .and_then(|id| u64::try_from(id).ok())
                    .filter(|id| *id > 0),
                title: w.title.trim().into(),
                author: w.author_name.join(", "),
                year: w
                    .first_publish_year
                    .map(|year| year.to_string())
                    .unwrap_or_default(),
                ..Book::default()
            };
            book.field("Subtitulo", &w.subtitle.unwrap_or_default());
            book.field("Obra Open Library", &w.key.unwrap_or_default());
            if let Some(n) = w.edition_count {
                book.field("Ediciones conocidas", &n.to_string());
            }
            book
        })
        .collect()
}

fn edition(mut records: HashMap<String, Edition>, isbn: String) -> Vec<Book> {
    records
        .remove(&format!("ISBN:{isbn}"))
        .filter(|e| !e.title.trim().is_empty())
        .map(|e| {
            let f = e.fields;
            let names = |key: &str| {
                f.get(key)
                    .and_then(|v| v.as_array())
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.get("name")?.as_str())
                    .collect::<Vec<_>>()
                    .join(" · ")
            };
            let mut book = Book {
                sources: vec!["Open Library".into()],
                publisher: names("publishers"),
                cover_id: f
                    .get("cover")
                    .and_then(|v| v.get("medium"))
                    .and_then(|v| v.as_str())
                    .and_then(|s| s.rsplit('/').next()?.strip_suffix("-M.jpg")?.parse().ok()),
                title: e.title.trim().into(),
                author: e
                    .authors
                    .into_iter()
                    .map(|a| a.name)
                    .collect::<Vec<_>>()
                    .join(", "),
                year: e.publish_date.unwrap_or_default(),
                isbn,
                ..Book::default()
            };
            for (key, label) in [
                ("publish_places", "LugarEdición"),
                ("subjects", "Descriptores"),
                ("series", "Colección"),
            ] {
                book.field(label, &names(key));
            }
            for (key, label) in [
                ("subtitle", "Subtitulo"),
                ("key", "Edición Open Library"),
                ("notes", "Notas"),
                ("pagination", "Extensión"),
                ("by_statement", "RestoPortada"),
                ("weight", "Peso"),
                ("physical_format", "Formato"),
                ("edition_name", "Edición"),
            ] {
                if let Some(value) = f.get(key).and_then(|v| v.as_str()) {
                    book.field(label, value);
                }
            }
            if let Some(pages) = f.get("number_of_pages").and_then(|v| v.as_u64()) {
                book.field("Páginas", &pages.to_string());
            }
            if let Some(ids) = f.get("identifiers").and_then(|v| v.as_object()) {
                for (key, list) in ids {
                    if let Some(vals) = list.as_array() {
                        book.field(
                            &format!("Identificador · {key}"),
                            &vals
                                .iter()
                                .filter_map(|v| v.as_str())
                                .collect::<Vec<_>>()
                                .join(", "),
                        );
                    }
                }
            }
            book
        })
        .into_iter()
        .collect()
}

pub fn search(query: Query) -> Result<Vec<Book>, &'static str> {
    let agent = client();
    match query {
        Query::Spain(isbn) => crate::spain::search(&agent, &isbn),
        Query::Title(title) => {
            let request = agent
                .get("https://openlibrary.org/search.json")
                .query("title", title)
                .query("lang", "es")
                .query(
                    "fields",
                    "title,author_name,first_publish_year,cover_i,key,subtitle,edition_count",
                )
                .query("limit", "12");
            get_json(request).map(titles)
        }
        Query::Isbn(isbn) => {
            let request = agent
                .get("https://openlibrary.org/api/books")
                .query("bibkeys", format!("ISBN:{isbn}"))
                .query("format", "json")
                .query("jscmd", "data");
            get_json(request).map(|records| edition(records, isbn))
        }
    }
}

fn get_json<T: serde::de::DeserializeOwned>(
    request: ureq::RequestBuilder<ureq::typestate::WithoutBody>,
) -> Result<T, &'static str> {
    request
        .call()
        .and_then(|mut response| response.body_mut().read_json())
        .map_err(|error| match error {
            ureq::Error::StatusCode(429) => {
                "Demasiadas consultas. Espera un poco y vuelve a buscar."
            }
            _ => "No se pudo consultar Open Library. Reintenta o añade el libro a mano.",
        })
}

pub fn client() -> ureq::Agent {
    ureq::Agent::config_builder()
        .user_agent("RustLibraryApp/0.5 (https://github.com/Tarusito/rust-library-app)")
        .timeout_global(Some(Duration::from_secs(12)))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinguishes_numeric_titles_and_codes() {
        assert_eq!(Query::parse("1984").unwrap(), Query::Title("1984".into()));
        assert_eq!(
            Query::parse("ISBN-10: 0306406152").unwrap(),
            Query::Isbn("9780306406157".into())
        );
        assert!(Query::parse("9780306406159").is_err());
    }
    #[test]
    fn missing_fields_and_unknown_books() {
        let list = titles(serde_json::from_str(r#"{"docs":[{"title":"El túnel"}]}"#).unwrap());
        assert_eq!(list[0].title, "El túnel");
        assert!(list[0].isbn.is_empty());
        assert!(edition(HashMap::new(), "9780306406157".into()).is_empty());
    }
    #[test]
    fn exact_edition_keeps_isbn() {
        let records = serde_json::from_str(
            r#"{"ISBN:9780306406157":{"title":"Test","authors":[{"name":"Ana"}]}}"#,
        )
        .unwrap();
        let list = edition(records, "9780306406157".into());
        assert_eq!(list[0].author, "Ana");
        assert_eq!(list[0].isbn, "9780306406157");
    }
    #[test]
    #[ignore = "Consultas reales a los dos catálogos"]
    fn live_catalog() {
        let spanish = search(Query::Spain("9788478884452".into())).unwrap();
        assert_eq!(spanish[0].isbn, "9788478884452");
        assert!(!spanish[0].author.is_empty());
        let books = search(Query::parse("El principito").unwrap()).unwrap();
        assert!(!books.is_empty());
        std::thread::sleep(Duration::from_secs(1));
        let books = search(Query::parse("9780306406157").unwrap()).unwrap();
        assert_eq!(books[0].isbn, "9780306406157");
    }
}
