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
    let mut books = parse(&html, isbn)?;
    // The result list is enough on its own, so a failure here only means fewer fields.
    if let Some(book) = books.first_mut()
        && let Some(path) = detail_link(&html, isbn)
        && let Ok(mut page) = agent.get(format!("https://www.mcu.es{path}")).call()
        && let Ok(html) = page.body_mut().read_to_string()
    {
        details(&html, book);
    }
    Ok(books)
}

fn detail_link(html: &str, isbn: &str) -> Option<String> {
    let doc = Html::parse_document(html);
    doc.select(&Selector::parse(".isbnResultado .camposCheck a").ok()?)
        .find(|a| isbn13(&a.text().collect::<String>()).as_deref() == Ok(isbn))
        .and_then(|a| a.value().attr("href"))
        .filter(|path| path.starts_with("/webISBN/tituloDetalle.do?"))
        .map(str::to_owned)
}

fn details(html: &str, book: &mut Book) {
    let doc = Html::parse_document(html);
    let select = |s| Selector::parse(s).expect("static catalogue selector");
    let clean = |text: String| {
        text.replace("[Ver títulos]", "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    if let Some(code) = doc.select(&select(".fichaISBN .cabInfAd strong")).next() {
        book.field("ISBN-10", &clean(code.text().collect()));
    }
    for row in doc.select(&select(".fichaISBN tr")) {
        let (Some(th), Some(td)) = (
            row.select(&select("th")).next(),
            row.select(&select("td")).next(),
        ) else {
            continue;
        };
        let name = clean(th.text().collect());
        let name = name.trim_end_matches(':');
        let mut values: Vec<_> = td
            .select(&select("span"))
            .map(|s| clean(s.text().collect()))
            .filter(|s| !s.is_empty())
            .collect();
        if values.is_empty() {
            values.push(clean(td.text().collect()));
        }
        let value = values.join(" · ");
        let label = match name {
            "Título" => continue,
            "Autor/es" => {
                // "Name ; tr." marks a contributor. The rest are authors.
                let (people, authors): (Vec<_>, Vec<_>) =
                    values.into_iter().partition(|p| p.contains(" ;"));
                if !authors.is_empty() {
                    book.author = authors.join(" · ");
                }
                let people: Vec<_> = people
                    .iter()
                    .filter_map(|p| p.split_once(" ;"))
                    .map(|(name, role)| format!("{name} ({})", role.trim()))
                    .collect();
                book.field("Colaboradores", &people.join(" · "));
                continue;
            }
            "Publicación" => {
                book.publisher = value;
                continue;
            }
            "Lengua de publicación" => "Lengua",
            "Lengua/s de traducción" => "Lengua original",
            "Fecha Edición" => "Fecha de edición",
            "Fecha Impresión" => "Fecha de impresión",
            "Descripción" => "Extensión",
            "Materia/s" => "Descriptores",
            "Precio" => "Precio de catálogo",
            other => other,
        };
        book.field(label, &value);
    }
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
    #[test]
    fn reads_the_detail_page() {
        let html = r#"<div class="fichaISBN"><div class="cabInfAd"><span>ISBN 10: <strong>84-7888-445-9</strong></span></div>
        <table><tr><th>Título:</th><td><strong>Un título</strong></td></tr>
        <tr><th>Autor/es:</th><td><span> Ana <a>[Ver títulos]</a></span><span> Luz Díaz
          ;
          tr. <a>[Ver títulos]</a></span></td></tr>
        <tr><th>Publicación:</th><td><span><a>Salamandra</a></span></td></tr>
        <tr><th>Descripción:</th><td>256 p.  22x14 cm </td></tr>
        <tr><th>Precio:</th><td>16.30 Euros</td></tr></table></div>"#;
        let mut book = Book::default();
        details(html, &mut book);
        assert_eq!((&*book.author, &*book.publisher), ("Ana", "Salamandra"));
        assert_eq!(book.fields["Colaboradores"], "Luz Díaz (tr.)");
        assert_eq!(book.fields["Extensión"], "256 p. 22x14 cm");
        assert_eq!(book.fields["Precio de catálogo"], "16.30 Euros");
        let list = r#"<div class="isbnResultado"><div class="camposCheck"><a href="/webISBN/tituloDetalle.do?a=1">978-84-7888-445-2</a></div></div>"#;
        assert!(detail_link(list, "9788478884452").is_some());
        assert!(detail_link(&list.replace("/webISBN", "https://x"), "9788478884452").is_none());
    }
}
