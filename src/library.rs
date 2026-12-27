use serde::{Deserialize, Serialize};

#[derive(Default, Deserialize, Serialize)]
pub struct Library {
    pub books: Vec<Book>,
    #[serde(default)]
    pub read_copies: std::collections::BTreeSet<String>,
}

#[derive(Default, Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct Book {
    pub title: String,
    pub publisher: String,
    pub local_id: Option<u64>,
    pub author: String,
    pub year: String,
    pub isbn: String,
    pub read: bool,
    pub sources: Vec<String>,
    pub fields: std::collections::BTreeMap<String, String>,
    pub cover_id: Option<u64>,
    // ABIES is read-only. Keep nested fields and nulls without copying them into app storage.
    #[serde(skip)]
    pub original: Option<std::sync::Arc<serde_json::Value>>,
}

impl Book {
    pub fn field(&mut self, label: &str, value: &str) {
        if !value.trim().is_empty() {
            self.fields
                .insert(label.to_owned(), value.trim().replace(" /**/ ", " · "));
        }
    }

    pub fn extra_search(&self) -> String {
        self.fields
            .iter()
            .filter(|(k, _)| {
                matches!(
                    k.as_str(),
                    "Subtitulo"
                        | "Colección"
                        | "CódigoExterno"
                        | "CódigoLocal"
                        | "CódigoEjemplar"
                        | "NumeroRegistro"
                        | "Signatura"
                        | "Descriptores"
                        | "Lengua"
                        | "CDUs"
                        | "Ubicación"
                        | "Autores"
                )
            })
            .map(|(_, v)| v.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    }
    pub fn same_edition(&self, other: &Self) -> bool {
        if !self.isbn.is_empty() && !other.isbn.is_empty() {
            return self.isbn == other.isbn;
        }
        crate::local::normalize(&self.title) == crate::local::normalize(&other.title)
            && (self.author.is_empty()
                || other.author.is_empty()
                || crate::local::normalize(&self.author) == crate::local::normalize(&other.author))
    }
    pub fn prepare(&mut self) -> Result<(), &'static str> {
        self.title = self.title.trim().into();
        self.author = self.author.trim().into();
        if self.title.is_empty() {
            return Err("Escribe un título.");
        }
        if self.isbn.trim().is_empty() {
            self.isbn.clear();
        } else {
            self.isbn = isbn13(&self.isbn)?;
        }
        Ok(())
    }
}

impl Library {
    pub fn contains(&self, candidate: &Book) -> bool {
        self.books.iter().any(|b| b.same_edition(candidate))
    }
    pub fn add(&mut self, mut book: Book) -> Result<(), &'static str> {
        book.prepare()?;
        if self.contains(&book) {
            return Err("Este libro ya está en tu biblioteca.");
        }
        self.books.insert(0, book);
        Ok(())
    }

    #[cfg(test)]
    pub fn read_count(&self) -> usize {
        self.books.iter().filter(|book| book.read).count()
    }
}

const INVALID: &str = "ISBN incorrecto. Revisa los 10 o 13 caracteres y el dígito de control.";

pub fn isbn13(text: &str) -> Result<String, &'static str> {
    let mut digits: String = text
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(*c, '-' | '=' | '–' | '‑' | '—'))
        .collect();
    if digits.len() == 10 && digits.is_ascii() {
        let mut sum = 0;
        for (i, c) in digits.chars().enumerate() {
            let digit = match c {
                'X' | 'x' if i == 9 => 10,
                _ => c.to_digit(10).ok_or(INVALID)?,
            };
            sum += digit * (10 - i as u32);
        }
        if sum % 11 != 0 {
            return Err(INVALID);
        }
        digits = format!("978{}", &digits[..9]);
        digits.push(check_digit(&digits));
    }
    if digits.len() != 13
        || !digits.bytes().all(|c| c.is_ascii_digit())
        || !(digits.starts_with("978") || digits.starts_with("979"))
        || digits.starts_with("9790")
        || !digits.ends_with(check_digit(&digits[..12]))
    {
        return Err(INVALID);
    }
    Ok(digits)
}

fn check_digit(prefix: &str) -> char {
    let sum: u32 = prefix
        .bytes()
        .zip([1, 3].into_iter().cycle())
        .map(|(c, weight)| u32::from(c - b'0') * weight)
        .sum();
    char::from(b'0' + ((10 - sum % 10) % 10) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn book(title: &str, isbn: &str) -> Book {
        Book {
            title: title.into(),
            isbn: isbn.into(),
            ..Book::default()
        }
    }

    #[test]
    fn converts_isbn10_including_x() {
        assert_eq!(isbn13("0-306-40615-2").unwrap(), "9780306406157");
        assert_eq!(isbn13(" 0 8044 2957 x ").unwrap(), "9780804429573");
        assert_eq!(isbn13("978-0-306-40615-7").unwrap(), "9780306406157");
    }

    #[test]
    fn invalid_numbers_and_other_products_are_rejected() {
        for input in [
            "",
            "0306406153",
            "9780306406156",
            "4006381333931",
            "97812X6406157",
            "xxxxxxxxxx",
        ] {
            assert!(isbn13(input).is_err());
        }
    }

    #[test]
    fn duplicate_editions_are_rejected() {
        let mut library = Library::default();
        library.add(book(" A ", "0306406152")).unwrap();
        assert!(library.add(book("B", "9780306406157")).is_err());
        library.add(book("A", "080442957X")).unwrap();
        assert_eq!(library.books.len(), 2);
    }

    #[test]
    fn titles_and_reading_progress() {
        let mut library = Library::default();
        assert!(library.add(book("  ", "")).is_err());
        library.add(book(" El túnel  ", "")).unwrap();
        assert!(library.add(book("EL TÚNEL", "")).is_err());
        assert_eq!(library.books[0].title, "El túnel");
        assert_eq!(library.read_count(), 0);
        library.books[0].read = true;
        assert_eq!(library.read_count(), 1);
    }

    #[test]
    fn migrates_saved_books_and_keeps_new_fields() {
        let mut library: Library = ron::from_str(r#"(books:[(title:"Dune",read:true)])"#).unwrap();
        assert_eq!(library.read_count(), 1);
        assert!(library.books[0].isbn.is_empty());
        library.add(book("Otro", "0306406152")).unwrap();
        let data = ron::to_string(&library).unwrap();
        let restored: Library = ron::from_str(&data).unwrap();
        assert_eq!(restored.books[0].isbn, "9780306406157");
        assert_eq!(restored.books[1].title, "Dune");
        assert!(restored.books[1].read);
    }
}
