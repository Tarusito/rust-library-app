use serde::{Deserialize, Serialize};

#[derive(Default, Deserialize, Serialize)]
pub struct Library {
    pub books: Vec<Book>,
}

#[derive(Deserialize, Serialize)]
pub struct Book {
    pub title: String,
    pub read: bool,
}

impl Library {
    pub fn add(&mut self, title: &str) -> Result<(), &'static str> {
        let title = title.trim();
        if title.is_empty() {
            return Err("Escribe un título.");
        }
        let key = title.to_lowercase();
        if self
            .books
            .iter()
            .any(|book| book.title.to_lowercase() == key)
        {
            return Err("Este título ya está en tu biblioteca.");
        }
        self.books.push(Book {
            title: title.into(),
            read: false,
        });
        Ok(())
    }

    pub fn read_count(&self) -> usize {
        self.books.iter().filter(|book| book.read).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_books_start_unread() {
        let mut library = Library::default();
        library.add("  Dune  ").unwrap();
        assert_eq!(library.books[0].title, "Dune");
        assert_eq!(library.read_count(), 0);
        library.books[0].read = true;
        assert_eq!(library.read_count(), 1);
    }

    #[test]
    fn blank_titles_are_rejected() {
        let mut library = Library::default();
        assert!(library.add(" \t ").is_err());
        assert!(library.books.is_empty());
    }

    #[test]
    fn duplicates_ignore_case_and_outer_whitespace() {
        let mut library = Library::default();
        library.add("El túnel").unwrap();
        assert!(library.add("  EL TÚNEL ").is_err());
        assert_eq!(library.books.len(), 1);
    }
}
