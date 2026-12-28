use crate::library::{Book, isbn13};
use serde::Deserialize;
use serde_json::Value;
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
    #[serde(default)]
    docs: Vec<Value>,
}

#[derive(Deserialize)]
struct Edition {
    title: String,
    #[serde(default)]
    authors: Vec<Author>,
    publish_date: Option<String>,
    #[serde(flatten)]
    fields: HashMap<String, Value>,
}

#[derive(Deserialize)]
struct Author {
    name: String,
}

const WORK_FIELDS: &str = "key,title,subtitle,author_name,first_publish_year,edition_count,cover_i,description,language,number_of_pages_median,ratings_average,ratings_count,subject,person,place,time,ddc,series_name,series_position";
// Popular works list hundreds of subjects and characters.
const MAX_ITEMS: usize = 30;

fn language(key: &str) -> &str {
    match key.trim_start_matches("/languages/") {
        "spa" => "español",
        "eng" => "inglés",
        "fre" | "fra" => "francés",
        "ger" | "deu" => "alemán",
        "ita" => "italiano",
        "por" => "portugués",
        "cat" => "catalán",
        "glg" => "gallego",
        "baq" | "eus" => "euskera",
        "lat" => "latín",
        "grc" => "griego antiguo",
        "gre" | "ell" => "griego",
        "rus" => "ruso",
        "pol" => "polaco",
        "dut" | "nld" => "neerlandés",
        "swe" => "sueco",
        "nor" => "noruego",
        "dan" => "danés",
        "fin" => "finés",
        "cze" | "ces" => "checo",
        "hun" => "húngaro",
        "rum" | "ron" => "rumano",
        "ukr" => "ucraniano",
        "tur" => "turco",
        "jpn" => "japonés",
        "chi" | "zho" => "chino",
        "kor" => "coreano",
        "ara" => "árabe",
        "heb" => "hebreo",
        other => other,
    }
}

// Open Library mixes plain strings, {"value"}, {"name"}, {"key"} and lists of any of them.
fn text(value: &Value) -> String {
    match value {
        Value::String(s) if s.starts_with("/languages/") => language(s).into(),
        Value::String(s) => s.trim().into(),
        Value::Number(n) => n.to_string(),
        Value::Array(list) => {
            let mut items: Vec<String> = Vec::new();
            for item in list.iter().map(text).filter(|s| !s.is_empty()) {
                if !items.iter().any(|s| s.eq_ignore_ascii_case(&item)) {
                    items.push(item);
                }
                if items.len() == MAX_ITEMS {
                    break;
                }
            }
            items.join(" · ")
        }
        Value::Object(map) => {
            let name = ["value", "name", "title", "url", "key"]
                .iter()
                .find_map(|k| map.get(*k))
                .map(text)
                .unwrap_or_default();
            match map.get("role").and_then(Value::as_str) {
                Some(role) if !name.is_empty() => format!("{name} ({role})"),
                _ => name,
            }
        }
        _ => String::new(),
    }
}

// Descriptions may end with Markdown links to other editions or to their source.
fn synopsis(value: &Value) -> String {
    let text = text(value).replace("\r\n", "\n");
    let end = ["----------", "([source]", "([Source]"]
        .iter()
        .filter_map(|mark| text.find(mark))
        .min()
        .unwrap_or(text.len());
    text[..end].trim().into()
}

/// Data shared by every edition of a work. It never replaces what the edition says.
fn work(book: &mut Book, doc: &Value) {
    let positive = |key: &str| doc[key].as_u64().filter(|n| *n > 0);
    book.cover_id = book.cover_id.or(positive("cover_i"));
    book.fill("Sinopsis", &synopsis(&doc["description"]));
    for (key, label) in [
        ("key", "Obra Open Library"),
        ("edition_count", "Ediciones conocidas"),
        ("first_publish_year", "Primera publicación"),
        ("subject", "Descriptores"),
        ("person", "Personajes"),
        ("place", "Lugares"),
        ("time", "Época"),
    ] {
        book.fill(label, &text(&doc[key]));
    }
    let codes: Vec<_> = doc["ddc"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .take(3)
        .collect();
    book.fill("Clasificación Dewey", &codes.join(" · "));
    if let Some(series) = doc["series_name"][0].as_str() {
        let position = doc["series_position"][0].as_str().unwrap_or("");
        let position = if position.is_empty() {
            String::new()
        } else {
            format!(", n.º {position}")
        };
        book.fill("Serie", &format!("{series}{position}"));
    }
    if !book.fields.contains_key("Páginas") && !book.fields.contains_key("Extensión") {
        book.fill("Páginas de media", &text(&doc["number_of_pages_median"]));
    }
    if let (Some(average), Some(votes)) =
        (doc["ratings_average"].as_f64(), positive("ratings_count"))
    {
        let average = format!("{average:.1}").replace('.', ",");
        let noun = if votes == 1 { "voto" } else { "votos" };
        book.fill("Valoración", &format!("{average} de 5 ({votes} {noun})"));
    }
}

fn titles(search: Search) -> Vec<Book> {
    search
        .docs
        .iter()
        .filter(|doc| !text(&doc["title"]).is_empty())
        .map(|doc| {
            let mut book = Book {
                sources: vec!["Open Library".into()],
                title: text(&doc["title"]),
                author: text(&doc["author_name"]).replace(" · ", ", "),
                year: text(&doc["first_publish_year"]),
                ..Book::default()
            };
            book.field("Subtitulo", &text(&doc["subtitle"]));
            if let Some(codes) = doc["language"].as_array() {
                let names: Vec<_> = codes
                    .iter()
                    .filter_map(|c| Some(language(c.as_str()?)))
                    .take(MAX_ITEMS)
                    .collect();
                book.field("Idiomas disponibles", &names.join(" · "));
            }
            work(&mut book, doc);
            book
        })
        .collect()
}

/// Fields that only the raw edition record includes.
fn details(book: &mut Book, raw: &Value) {
    book.fill("Sinopsis", &synopsis(&raw["description"]));
    for (key, label) in [
        ("subtitle", "Subtitulo"),
        ("languages", "Lengua"),
        ("translated_from", "Lengua original"),
        ("translation_of", "Título original"),
        ("other_titles", "Otros títulos"),
        ("series", "Colección"),
        ("edition_name", "Edición"),
        ("contributors", "Colaboradores"),
        ("contributions", "Colaboradores"),
        ("by_statement", "RestoPortada"),
        ("first_sentence", "Primera frase"),
        ("genres", "Género"),
        ("subjects", "Descriptores"),
        ("table_of_contents", "Contenido"),
        ("publish_places", "LugarEdición"),
        ("copyright_date", "Fecha de copyright"),
        ("physical_format", "Formato"),
        ("physical_dimensions", "Dimensiones"),
        ("weight", "Peso"),
        ("pagination", "Extensión"),
        ("number_of_pages", "Páginas"),
        ("notes", "Notas"),
        ("dewey_decimal_class", "Clasificación Dewey"),
        ("lc_classifications", "Clasificación LC"),
        ("isbn_10", "ISBN-10"),
        ("oclc_numbers", "OCLC"),
        ("lccn", "LCCN"),
    ] {
        book.fill(label, &text(&raw[key]));
    }
    if let Some(id) = raw["ocaid"].as_str() {
        book.fill(
            "Ejemplar digitalizado",
            &format!("https://archive.org/details/{id}"),
        );
    }
}

fn edition(mut records: HashMap<String, Edition>, isbn: String) -> Vec<Book> {
    records
        .remove(&format!("ISBN:{isbn}"))
        .filter(|e| !e.title.trim().is_empty())
        .map(|e| {
            let f = e.fields;
            let names = |key: &str| f.get(key).map(text).unwrap_or_default();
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
                ("subject_people", "Personajes"),
                ("subject_places", "Lugares"),
                ("subject_times", "Época"),
                ("table_of_contents", "Contenido"),
                ("url", "Ficha en Open Library"),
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
            for group in ["identifiers", "classifications"] {
                let Some(ids) = f.get(group).and_then(|v| v.as_object()) else {
                    continue;
                };
                for (key, list) in ids {
                    let label = match key.as_str() {
                        // Already shown as the ISBN and the edition link.
                        "isbn_13" | "openlibrary" => continue,
                        "isbn_10" => "ISBN-10",
                        "oclc" => "OCLC",
                        "lccn" => "LCCN",
                        "goodreads" => "Goodreads",
                        "librarything" => "LibraryThing",
                        "depósito_legal" => "DepósitoLegal",
                        "dewey_decimal_class" => "Clasificación Dewey",
                        "lc_classifications" => "Clasificación LC",
                        other => &format!("Identificador · {other}"),
                    };
                    book.fill(label, &text(list));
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
                .query("fields", WORK_FIELDS)
                .query("limit", "12");
            get_json(request).map(titles)
        }
        Query::Isbn(isbn) => {
            let api = |command: &str| {
                agent
                    .get("https://openlibrary.org/api/books")
                    .query("bibkeys", format!("ISBN:{isbn}"))
                    .query("format", "json")
                    .query("jscmd", command)
            };
            // Only the first request is essential. The other two complete the record.
            let (data, raw, search) = std::thread::scope(|s| {
                let raw = s.spawn(|| get_json::<HashMap<String, Value>>(api("details")).ok());
                let search = s.spawn(|| {
                    get_json::<Search>(
                        agent
                            .get("https://openlibrary.org/search.json")
                            .query("q", format!("isbn:{isbn}"))
                            .query("lang", "es")
                            .query("fields", WORK_FIELDS)
                            .query("limit", "1"),
                    )
                    .ok()
                });
                (
                    get_json(api("data")),
                    raw.join().ok().flatten(),
                    search.join().ok().flatten(),
                )
            });
            let mut books = edition(data?, isbn.clone());
            if let Some(book) = books.first_mut() {
                if let Some(raw) = raw.as_ref().and_then(|r| r.get(&format!("ISBN:{isbn}"))) {
                    details(book, &raw["details"]);
                }
                if let Some(doc) = search.as_ref().and_then(|s| s.docs.first()) {
                    work(book, doc);
                }
            }
            Ok(books)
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
        .user_agent("RustLibraryApp/0.7 (https://github.com/Tarusito/rust-library-app)")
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
    fn edition_and_work_complete_each_other() {
        let records = serde_json::from_str(
            r#"{"ISBN:9780306406157":{"title":"Test","subjects":[{"name":"Magia","url":"x"},{"name":"MAGIA"}],
            "identifiers":{"isbn_13":["9780306406157"],"goodreads":["1"],"depósito_legal":["B 1"]}}}"#,
        )
        .unwrap();
        let mut book = edition(records, "9780306406157".into()).remove(0);
        details(
            &mut book,
            &serde_json::json!({"description":{"type":"/type/text","value":"De la edición.\r\n----------\r\nOtros"},
            "languages":[{"key":"/languages/spa"}],"translation_of":"Original","number_of_pages":254,
            "contributors":[{"role":"Traductor","name":"Luz"}]}),
        );
        work(
            &mut book,
            &serde_json::json!({"description":"De la obra","ratings_average":4.224,"ratings_count":10,
            "series_name":["Saga"],"series_position":["1"],"number_of_pages_median":300,"cover_i":-1}),
        );
        let f = &book.fields;
        assert_eq!(f["Descriptores"], "Magia");
        assert_eq!(f["DepósitoLegal"], "B 1");
        assert_eq!(f["Sinopsis"], "De la edición.");
        assert_eq!(f["Lengua"], "español");
        assert_eq!(f["Colaboradores"], "Luz (Traductor)");
        assert_eq!(f["Páginas"], "254");
        assert_eq!(f["Valoración"], "4,2 de 5 (10 votos)");
        assert_eq!(f["Serie"], "Saga, n.º 1");
        assert!(!f.contains_key("Páginas de media") && book.cover_id.is_none());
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
