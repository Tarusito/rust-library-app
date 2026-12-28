use crate::{
    catalog::{Query, client},
    library::{Book, isbn13},
    local::normalize,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Response {
    success: bool,
    #[serde(default)]
    data: Vec<Row>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Row {
    titulo: String,
    autores: String,
    isbn: String,
    fecha_de_publicacion: String,
    editorial: String,
    #[serde(flatten)]
    fields: std::collections::BTreeMap<String, String>,
}

// The BNE index tokenizes hyphenated ISBNs. Query both forms and check each returned identifier.
fn terms(code: &str) -> String {
    let mut keys = vec![code.to_owned()];
    if let Ok(number) = code.parse::<isbn::Isbn13>() {
        if let Ok(s) = number.hyphenate() {
            keys.push(s.replace('-', " "));
        }
        if let Ok(short) = isbn::Isbn10::try_from(number) {
            keys.push(short.to_string());
            if let Ok(s) = short.hyphenate() {
                keys.push(s.replace('-', " "));
            }
        }
    }
    keys.join(" OR ")
}

// MARC text such as "|a Balzac|l Español". Repeated fields are separated by /**/.
fn subfields(text: &str, code: char) -> Vec<&str> {
    text.split(" /**/ ")
        .flat_map(|field| field.split('|'))
        .filter_map(|part| part.strip_prefix(code)?.strip_prefix(' '))
        .map(|s| s.trim().trim_end_matches([',', ';', ':', '/', ' ']))
        .filter(|s| !s.is_empty())
        .collect()
}

fn books(rows: Vec<Row>, query: &Query) -> Vec<Book> {
    let mut hits = Vec::new();
    for row in rows {
        if row.titulo.trim().is_empty() {
            continue;
        }
        let mut codes = row
            .isbn
            .split_whitespace()
            .filter_map(|s| isbn13(s.trim_matches([',', ';', ':'])).ok());
        let isbn = match query {
            Query::Isbn(code) | Query::Spain(code) => {
                if !codes.any(|c| c == *code) {
                    continue;
                }
                code.clone()
            }
            Query::Title(_) => codes.next().unwrap_or_default(),
        };
        let mut book = Book {
            sources: vec!["BNE".into()],
            title: row.titulo.trim_end_matches([' ', ':', '/']).into(),
            author: row.autores.replace(" /**/ ", " · ").replace(", ( ", " ("),
            isbn,
            year: row.fecha_de_publicacion,
            publisher: row.editorial.trim_end_matches([',', ' ']).into(),
            ..Book::default()
        };
        book.field("ISBN de la ficha", &row.isbn);
        for (field, label) in [
            ("id", "ID BNE"),
            ("pais_de_publicacion", "País"),
            ("lengua_principal", "Lengua"),
            ("lengua_original", "Lengua original"),
            ("deposito_legal", "DepósitoLegal"),
            ("cdu", "CDUs"),
            ("mencion_de_autores", "RestoPortada"),
            ("edicion", "Edición"),
            ("lugar_de_publicacion", "LugarEdición"),
            ("extension", "Extensión"),
            ("otras_caracteristicas_fisicas", "CaracterísticasFísicas"),
            ("dimensiones", "Dimensiones"),
            ("serie", "Colección"),
            ("tema", "Descriptores"),
            ("otros_titulos", "Otros títulos"),
            ("notas", "Notas"),
            ("nota_de_contenido", "Contenido"),
            ("premios", "Premios"),
            ("material_anejo", "Material adicional"),
            ("genero_forma", "Género"),
            ("otras_lenguas", "Otras lenguas"),
            ("nipo", "NIPO"),
        ] {
            if let Some(v) = row.fields.get(field) {
                book.field(label, v);
            }
        }
        for (field, part, label) in [
            ("t_245", "b ", "Subtitulo"),
            ("t_490", "v ", "NúmeroColección"),
        ] {
            if let Some(value) = row
                .fields
                .get(field)
                .and_then(|v| v.split('|').find_map(|s| s.strip_prefix(part)))
            {
                book.field(label, value);
            }
        }
        let raw = |field: &str| row.fields.get(field).map(String::as_str).unwrap_or("");
        // MONOMODER-RECELE: "Monografía electrónica"
        let kind = raw("tipo_de_documento");
        book.field("TipoFondo", kind.split('"').nth(1).unwrap_or(kind));
        for (field, code, label) in [
            ("t_856", 'u', "Enlace digital"),
            ("t_653", 'a', "Palabras clave"),
            ("t_504", 'a', "Bibliografía"),
            ("t_546", 'a', "Nota de lengua"),
            ("t_020", 'q', "Encuadernación"),
            ("t_024", 'a', "Otros identificadores"),
        ] {
            book.fill(label, &subfields(raw(field), code).join(" · "));
        }
        // 240 holds a uniform title. It is the original one when the record names a translation.
        let uniform = subfields(raw("t_240"), 'a').join(" · ");
        let translated =
            !raw("lengua_original").is_empty() || !subfields(raw("t_240"), 'l').is_empty();
        book.fill(
            if translated {
                "Título original"
            } else {
                "Título uniforme"
            },
            &uniform,
        );
        if let Some(title) = ["t_594", "t_500"]
            .iter()
            .flat_map(|f| subfields(raw(f), 'a'))
            .find_map(|note| note.strip_prefix("Título original:"))
        {
            book.fill("Título original", title);
        }
        let people: Vec<_> = raw("t_700")
            .split(" /**/ ")
            .filter_map(|person| {
                let name = subfields(person, 'a');
                let role = subfields(person, 'e');
                (!name.is_empty() && !role.is_empty())
                    .then(|| format!("{} ({})", name.join(" "), role.join(", ")))
            })
            .collect();
        book.fill("Colaboradores", &people.join(" · "));
        let formats: Vec<_> = raw("t_776")
            .split(" /**/ ")
            .filter_map(|other| {
                let code = subfields(other, 'z').join(", ");
                let size = subfields(other, 'h').join(", ");
                (!code.is_empty()).then(|| {
                    if size.is_empty() {
                        code
                    } else {
                        format!("{code} ({size})")
                    }
                })
            })
            .collect();
        book.fill("Otros formatos", &formats.join(" · "));
        hits.push(book);
    }
    if let Query::Title(title) = query {
        let q = normalize(title);
        hits.sort_by_cached_key(|b| {
            let t = normalize(&b.title);
            (t != q, !t.starts_with(&q), !t.contains(&q))
        });
    }
    hits
}

pub fn search(query: Query) -> Result<Vec<Book>, &'static str> {
    const ERROR: &str = "La BNE no respondió correctamente.";
    let (field, value) = match &query {
        Query::Title(t) => (
            "titulo",
            normalize(t)
                .split_whitespace()
                .filter(|w| !matches!(*w, "or" | "and" | "not" | "null"))
                .collect::<Vec<_>>()
                .join(" "),
        ),
        Query::Isbn(c) | Query::Spain(c) => ("isbn", terms(c)),
    };
    if value.is_empty() {
        return Err("Prueba con otro título.");
    }
    let mut response = client()
        .get("https://apidatosabiertos.bne.es/api/mon")
        .query(field, value)
        .query(
            "fields",
            "id,titulo,autores,isbn,fecha_de_publicacion,editorial,pais_de_publicacion,lengua_principal,lengua_original,deposito_legal,cdu,mencion_de_autores,edicion,lugar_de_publicacion,extension,otras_caracteristicas_fisicas,dimensiones,serie,tema,otros_titulos,notas,nota_de_contenido,premios,material_anejo,genero_forma,tipo_de_documento,t_245,t_490,otras_lenguas,nipo,t_020,t_024,t_240,t_500,t_504,t_546,t_594,t_653,t_700,t_776,t_856",
        )
        .query("rowid", "150-0")
        .call()
        .map_err(|_| ERROR)?;
    let result: Response = response.body_mut().read_json().map_err(|_| ERROR)?;
    if !result.success {
        return Err(ERROR);
    }
    Ok(books(result.data, &query))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_matches_include_old_isbns() {
        let code = "9788478886500";
        assert!(terms(code).contains("84 7888 650 8"));
        let rows = vec![
            Row {
                titulo: "A:".into(),
                isbn: "84-7888-650-8 /**/ 978-84-7888-445-2".into(),
                ..Row::default()
            },
            Row {
                titulo: "B".into(),
                isbn: "84-7888-445-2".into(),
                ..Row::default()
            },
        ];
        let result = books(rows, &Query::Isbn(code.into()));
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].title, "A");
        assert_eq!(result[0].isbn, code);
    }
    #[test]
    fn reads_marc_details() {
        let fields = [
            (
                "t_240",
                "|a Balzac et la petite tailleuse chinoise|l Español",
            ),
            ("t_700", "|a Serrat, Manuel|e trad. /**/ |a Otra persona"),
            (
                "t_776",
                "|t A|h 575 p.|z 978-84-08-09310-7|w 99 /**/ |t A|z 84-1",
            ),
        ];
        let row = Row {
            titulo: "Balzac".into(),
            fields: fields.map(|(k, v)| (k.into(), v.into())).into(),
            ..Row::default()
        };
        let found = books(vec![row], &Query::Title("balzac".into()));
        let f = &found[0].fields;
        assert_eq!(
            f["Título original"],
            "Balzac et la petite tailleuse chinoise"
        );
        assert_eq!(f["Colaboradores"], "Serrat, Manuel (trad.)");
        assert_eq!(f["Otros formatos"], "978-84-08-09310-7 (575 p.) · 84-1");
    }
    #[test]
    #[ignore = "Consulta real a la BNE"]
    fn live_bne() {
        let result = search(Query::parse("9788478886500").unwrap()).unwrap();
        assert!(result.iter().any(|b| b.title.contains("Balzac")));
        let result = search(Query::parse("El árbol generoso").unwrap()).unwrap();
        assert!(
            result
                .iter()
                .any(|b| normalize(&b.title).contains("arbol generoso"))
        );
    }
}
