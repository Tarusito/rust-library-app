// The Spanish ISBN catalogue uses a session-bound search form, not a JSON API.
// Only accept a result if the ISBN in the record matches the requested number.
use crate::library::{Book, isbn13};
use scraper::{Html, Selector};

const UNAVAILABLE: &str = "No se pudo consultar ISBN España. Puedes añadir el libro a mano.";

pub fn search(agent: &ureq::Agent, isbn: &str) -> Result<Vec<Book>, &'static str> {
    let mut form = agent.get("https://www.mcu.es/webISBN/tituloSimpleFilter.do?cache=init&prev_layout=busquedaisbn&layout=busquedaisbn&language=es")
        .call().map_err(|_| UNAVAILABLE)?;
    form.body_mut().read_to_vec().map_err(|_| UNAVAILABLE)?;
    let html = agent
        .post("https://www.mcu.es/webISBN/tituloSimpleDispatch.do")
        .send_form([
            ("params.forzaQuery", "N"),
            ("params.cdispo", "A"),
            ("params.cisbnExt", isbn),
            ("params.liConceptosExt[0].texto", ""),
            ("action", "Buscar"),
            ("language", "es"),
            ("prev_layout", "busquedaisbn"),
            ("layout", "busquedaisbn"),
        ])
        .map_err(|_| UNAVAILABLE)?
        .body_mut()
        .read_to_string()
        .map_err(|_| UNAVAILABLE)?;
    parse(&html, isbn)
}

fn parse(html: &str, isbn: &str) -> Result<Vec<Book>, &'static str> {
    let doc = Html::parse_document(html);
    let select = |s| Selector::parse(s).expect("static catalogue selector");
    if doc
        .select(&select("#aviso"))
        .any(|n| n.text().any(|t| t.contains("No se ha encontrado")))
    {
        return Ok(vec![]);
    }
    for row in doc.select(&select(".isbnResultado")) {
        let field = |s| {
            row.select(&select(s))
                .next()
                .map(|n| n.text().collect::<String>().trim().to_owned())
        };
        let Some(code) = field(".camposCheck a") else {
            continue;
        };
        if isbn13(&code).as_deref() != Ok(isbn) {
            continue;
        }
        let title = field(".isbnResDescripcion strong a")
            .filter(|s| !s.is_empty())
            .ok_or(UNAVAILABLE)?;
        let author = row
            .select(&select(".isbnResDescripcion p"))
            .find(|p| p.text().any(|t| t.contains("Autor/es")))
            .and_then(|p| p.select(&select("strong")).next())
            .map(|n| {
                n.text()
                    .collect::<String>()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default();
        let year = field(".isbnResDescripcion strong")
            .and_then(|text| {
                text.rsplit_once('(')
                    .map(|(_, y)| y.trim_end_matches(')').to_owned())
            })
            .filter(|s| s.len() == 4 && s.bytes().all(|c| c.is_ascii_digit()))
            .unwrap_or_default();
        return Ok(vec![Book {
            sources: vec!["ISBN España".into()],
            title,
            author,
            year,
            isbn: isbn.to_owned(),
            ..Book::default()
        }]);
    }
    Err(UNAVAILABLE)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_accepts_the_exact_isbn() {
        let html = r#"<div class="isbnResultado"><div class="camposCheck"><a>978-84-7888-445-2</a></div>
        <div class="isbnResDescripcion"><p><strong><a>Un título</a> (1999)</strong></p>
        <p>Autor/es:&nbsp;<strong>Ana</strong></p></div></div>"#;
        let found = parse(html, "9788478884452").unwrap();
        assert_eq!(found[0].author, "Ana");
        assert_eq!(found[0].year, "1999");
        assert!(parse(html, "9780306406157").is_err());
    }
}
