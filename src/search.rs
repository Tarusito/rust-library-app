use crate::{
    bne,
    catalog::{self, Query},
    library::Book,
    local::normalize,
};

type Response = Result<Vec<Book>, &'static str>;

pub struct Results {
    pub books: Vec<Book>,
    pub warning: Option<&'static str>,
}

pub fn lookup(query: Query) -> Result<Results, &'static str> {
    if matches!(query, Query::Spain(_)) {
        return catalog::search(query).map(|books| Results {
            books,
            warning: None,
        });
    }
    let copy = query.clone();
    let bne = std::thread::spawn(move || bne::search(copy));
    let open = catalog::search(query);
    combine(bne.join().unwrap_or(Err("La BNE no respondió.")), open)
}

fn year(text: &str) -> Option<&str> {
    text.split(|c: char| !c.is_ascii_digit())
        .find(|s| s.len() == 4)
}

fn combine(bne: Response, open: Response) -> Result<Results, &'static str> {
    let (mut books, other) = match (bne, open) {
        (Ok(a), Ok(b)) => (a, b),
        (Ok(books), Err(_)) => {
            return Ok(Results {
                books,
                warning: Some("Open Library no respondió. Se muestran los resultados de la BNE."),
            });
        }
        (Err(_), Ok(books)) => {
            return Ok(Results {
                books,
                warning: Some("La BNE no respondió. Se muestran los resultados de Open Library."),
            });
        }
        (Err(_), Err(_)) => {
            return Err("Ninguno de los dos catálogos respondió. Vuelve a intentarlo.");
        }
    };
    let mut separate = Vec::new();
    for other in other {
        // Work-level hits and conflicting titles are not evidence of the same edition.
        if let Some(book) = books.iter_mut().find(|b| {
            !other.isbn.is_empty()
                && b.isbn == other.isbn
                && normalize(&b.title) == normalize(&other.title)
                && !matches!((year(&b.year),year(&other.year)),(Some(a),Some(b)) if a!=b)
        }) {
            book.sources.extend(other.sources);
            book.cover_id = book.cover_id.or(other.cover_id);
            for (key, value) in other.fields {
                if let Some(v) = book.fields.get(&key) {
                    if v != &value {
                        book.fields.insert(format!("Open Library · {key}"), value);
                    }
                } else {
                    book.fields.insert(key, value);
                }
            }
            for (label, to, from) in [
                ("Autor", &mut book.author, other.author),
                ("Editorial", &mut book.publisher, other.publisher),
                ("Año", &mut book.year, other.year),
            ] {
                if to.is_empty() {
                    *to = from;
                } else if !from.is_empty() && *to != from {
                    book.fields.insert(format!("Open Library · {label}"), from);
                }
            }
        } else {
            separate.push(other);
        }
    }
    books.sort_by_key(|book| std::cmp::Reverse(book.sources.len()));
    let mut mixed = Vec::with_capacity(books.len() + separate.len());
    let mut left = books.into_iter();
    let mut right = separate.into_iter();
    while left.len() + right.len() > 0 {
        mixed.extend(left.next());
        mixed.extend(right.next());
    }
    Ok(Results {
        books: mixed,
        warning: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hit(source: &str, title: &str) -> Book {
        Book {
            title: title.into(),
            isbn: "9780306406157".into(),
            sources: vec![source.into()],
            ..Default::default()
        }
    }
    #[test]
    fn does_not_attach_cover_to_different_printing() {
        let mut a = hit("BNE", "Libro");
        a.year = "2011".into();
        let mut b = hit("Open Library", "Libro");
        b.year = "June 2001".into();
        b.cover_id = Some(123);
        let results = combine(Ok(vec![a]), Ok(vec![b])).unwrap();
        assert_eq!(results.books.len(), 2);
        assert!(results.books[0].cover_id.is_none());
    }
    #[test]
    fn only_merges_supported_editions() {
        let a = hit("BNE", "Un libro");
        let mut b = hit("Open Library", "UN LIBRO");
        b.cover_id = Some(7);
        let rows = combine(Ok(vec![a.clone()]), Ok(vec![b.clone()]))
            .unwrap()
            .books;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].sources, ["BNE", "Open Library"]);
        assert_eq!(rows[0].cover_id, Some(7));
        b.title = "Otro libro".into();
        assert_eq!(
            combine(Ok(vec![a.clone()]), Ok(vec![b]))
                .unwrap()
                .books
                .len(),
            2
        );
        let partial = combine(Err("timeout"), Ok(vec![a])).unwrap();
        assert!(partial.warning.is_some());
        assert_eq!(partial.books.len(), 1);
        assert!(combine(Err("timeout"), Err("timeout")).is_err());
    }
}
