use crate::{
    covers::{self, Cover, Covers},
    library::Book,
    search, view,
};
use eframe::egui::{self, RichText, vec2};
use std::sync::mpsc::{self, Receiver, TryRecvError};

type Lookup = Receiver<Result<Book, &'static str>>;

/// Where the record comes from. The number is its position in that list.
#[derive(Clone, Copy, PartialEq)]
pub enum Origin {
    Shelf(usize),
    Result(usize),
}

pub enum Action {
    None,
    Close,
    Read(bool),
    Remove,
    Enriched(Box<Book>),
}

pub struct Details {
    pub origin: Origin,
    book: Book,
    removable: bool,
    lookup: Option<Lookup>,
    message: &'static str,
    cover_requested: bool,
}

pub fn label(k: &str) -> &str {
    match k {
        "Titulo" => "Título",
        "Lengua" => "Idioma",
        "Lengua original" => "Idioma original",
        "Descriptores" => "Temas",
        "CDUs" => "CDU",
        "LugarEdición" => "Lugar de edición",
        "Subtitulo" => "Subtítulo",
        "DepósitoLegal" => "Depósito legal",
        "CódigoEjemplar" => "Código de ejemplar",
        "NumeroRegistro" => "Número de registro",
        "NúmeroColección" => "Número de colección",
        "TipoFondo" => "Tipo de fondo",
        "TipoEjemplar" => "Tipo de ejemplar",
        "CaracterísticasFísicas" => "Características físicas",
        "NotasEjemplar" => "Notas del ejemplar",
        "RestoPortada" => "Mención de autoría",
        "CodigoPaís" => "Código de país",
        "CodigoLengua" => "Código de lengua",
        "CódigoExterno" => "Código externo",
        "CódigoLocal" => "Código local",
        "ISBNEjemplar" => "ISBN del ejemplar",
        "AbiesIdFondo" => "ID de fondo ABIES",
        "AbiesIdEjemplar" => "ID de ejemplar ABIES",
        _ => k,
    }
}

const SECTIONS: [(&str, &[&str]); 5] = [
    (
        "La obra",
        &[
            "Valoración",
            "Título original",
            "Título uniforme",
            "Lengua original",
            "Primera publicación",
            "Serie",
            "Género",
            "Premios",
            "Personajes",
            "Lugares",
            "Época",
            "Primera frase",
            "Contenido",
            "Otros títulos",
            "Ediciones conocidas",
            "Idiomas disponibles",
            "Páginas de media",
        ],
    ),
    (
        "La edición",
        &[
            "Autores",
            "Colaboradores",
            "RestoPortada",
            "Edición",
            "LugarEdición",
            "Fecha de edición",
            "Fecha de impresión",
            "Fecha de copyright",
            "País",
            "Lengua",
            "Otras lenguas",
            "Nota de lengua",
            "Colección",
            "NúmeroColección",
            "Páginas",
            "Extensión",
            "Dimensiones",
            "Peso",
            "Formato",
            "Encuadernación",
            "CaracterísticasFísicas",
            "Material adicional",
            "Otros formatos",
            "Precio de catálogo",
            "Notas del catálogo",
            "Bibliografía",
            "TipoFondo",
        ],
    ),
    (
        "Temas y clasificación",
        &[
            "Descriptores",
            "Palabras clave",
            "CDUs",
            "Clasificación Dewey",
            "Clasificación LC",
        ],
    ),
    (
        "Tu ejemplar",
        &[
            "Signatura",
            "Ubicación",
            "CódigoEjemplar",
            "NumeroRegistro",
            "TipoEjemplar",
            "Prestado",
            "Procedencia",
            "Fecha",
            "Importe",
            "Moneda",
            "Lote",
            "Notas",
            "NotasEjemplar",
        ],
    ),
    (
        "Enlaces e identificadores",
        &[
            "Ficha en Open Library",
            "Ejemplar digitalizado",
            "Enlace digital",
            "ISBN-10",
            "ISBN2",
            "ISBNEjemplar",
            "ISBN de la ficha",
            "DepósitoLegal",
            "NIPO",
            "ID BNE",
            "OCLC",
            "LCCN",
            "Goodreads",
            "LibraryThing",
            "Otros identificadores",
            "Edición Open Library",
            "Obra Open Library",
        ],
    ),
];

fn line(ui: &mut egui::Ui, k: &str, v: &str) {
    let v = v.trim();
    if v.is_empty() {
        return;
    }
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(168.);
            ui.add(egui::Label::new(RichText::new(label(k)).color(view::MUTED)).wrap());
        });
        ui.vertical(|ui| {
            if v.starts_with("https://") || v.starts_with("http://openlibrary.org/") {
                ui.add(egui::Hyperlink::from_label_and_url(
                    RichText::new(v).underline(),
                    v,
                ));
            } else {
                ui.add(
                    egui::Label::new(v.replace(" · ", "; "))
                        .wrap()
                        .selectable(true),
                );
            }
        });
    });
    view::hairline(ui);
}

fn nested(ui: &mut egui::Ui, k: &str, v: &serde_json::Value) {
    use serde_json::Value;
    match v {
        Value::Object(map) if !map.is_empty() => {
            ui.collapsing(label(k), |ui| {
                for (key, value) in map {
                    nested(ui, key, value);
                }
            });
        }
        Value::Array(a) if !a.is_empty() => {
            ui.collapsing(format!("{} ({})", label(k), a.len()), |ui| {
                for (i, item) in a.iter().enumerate() {
                    nested(ui, &format!("{} {}", label(k), i + 1), item);
                }
            });
        }
        Value::Null | Value::Object(_) | Value::Array(_) => line(ui, k, "—"),
        Value::String(s) => line(ui, k, if s.trim().is_empty() { "—" } else { s }),
        Value::Bool(v) => line(ui, k, if *v { "Sí" } else { "No" }),
        _ => line(ui, k, &v.to_string()),
    }
}

impl Details {
    pub fn new(ctx: &egui::Context, book: &Book, origin: Origin, removable: bool) -> Self {
        let mut details = Self {
            origin,
            book: book.clone(),
            removable,
            lookup: None,
            message: "",
            cover_requested: false,
        };
        // A result comes from a query that the catalogues already received.
        if matches!(origin, Origin::Result(_)) && !book.isbn.is_empty() {
            details.complete(ctx, false);
        }
        details
    }

    fn complete(&mut self, ctx: &egui::Context, spain: bool) {
        let (tx, rx) = mpsc::channel();
        let (ctx, book) = (ctx.clone(), self.book.clone());
        std::thread::spawn(move || {
            let _ = tx.send(search::enrich(book, spain));
            ctx.request_repaint();
        });
        self.lookup = Some(rx);
        self.message = "";
    }

    fn poll(&mut self) -> Action {
        let Some(rx) = &self.lookup else {
            return Action::None;
        };
        let result = match rx.try_recv() {
            Err(TryRecvError::Empty) => return Action::None,
            Err(TryRecvError::Disconnected) => Err("La búsqueda se interrumpió."),
            Ok(result) => result,
        };
        self.lookup = None;
        match result {
            Ok(book) => {
                self.book.absorb(&book);
                if matches!(self.origin, Origin::Shelf(_)) {
                    self.message = "Ficha completada y guardada.";
                }
                Action::Enriched(Box::new(book))
            }
            Err(message) => {
                // Nobody asked for the automatic lookup, so its failure is not reported.
                if matches!(self.origin, Origin::Shelf(_)) {
                    self.message = message;
                }
                Action::None
            }
        }
    }

    /// The book itself and what can be done with it.
    fn side(&mut self, ui: &mut egui::Ui, covers: &mut Covers) -> Action {
        let mut action = Action::None;
        let shelf = matches!(self.origin, Origin::Shelf(_));
        let online = covers.auto || !shelf || self.cover_requested;
        let (missing, pending) = match covers.get(ui.ctx(), &self.book, online) {
            Some(Cover::Absent) => (None, !online),
            Some(Cover::Failed(message)) => (Some(*message), false),
            _ => (None, false),
        };
        let texture = covers.texture(ui.ctx(), &self.book, online);
        let width = ui.available_width();
        // On a low window the actions still show under the cover.
        let height = (ui.clip_rect().height() - 190.).clamp(180., width * 1.45);
        ui.spacing_mut().item_spacing.y = 0.;
        let (r, _) = ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
        view::cover(ui, r, &self.book, texture.as_ref());
        view::ink_rule(ui);
        ui.spacing_mut().item_spacing.y = 10.;
        ui.add_space(12.);
        if pending
            && ui
                .link(RichText::new("Ver portada en Open Library").underline())
                .clicked()
        {
            self.cover_requested = true;
        }
        if let Some(message) = missing.filter(|_| self.cover_requested) {
            ui.add(egui::Label::new(view::note(message)).wrap());
        }
        if texture.is_some()
            && let Some(key) = covers::key(&self.book)
        {
            ui.hyperlink_to(
                RichText::new("Ver en grande").underline(),
                format!("https://covers.openlibrary.org/b/{key}-L.jpg"),
            );
        }
        if shelf {
            let mut read = self.book.read;
            if view::read_toggle(ui, &mut read) {
                self.book.read = read;
                action = Action::Read(read);
            }
            if !self.book.isbn.is_empty()
                && ui
                    .add_enabled_ui(self.lookup.is_none(), |ui| {
                        let text = view::strong("Completar desde los catálogos", 14.);
                        ui.add_sized([width, 38.], egui::Button::new(text))
                    })
                    .inner
                    .on_hover_text("Consulta el ISBN en BNE, Open Library e ISBN España y añade solo lo que falta")
                    .clicked()
            {
                self.complete(ui.ctx(), true);
            }
            if self.removable
                && ui
                    .add_sized(
                        [width, 38.],
                        egui::Button::new("Quitar de Mis libros").fill(view::PAPER),
                    )
                    .clicked()
            {
                action = Action::Remove;
            }
        }
        if self.lookup.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(view::note("Buscando más datos…"));
            });
        }
        if !self.message.is_empty() {
            ui.add(egui::Label::new(view::note(self.message)).wrap());
        }
        action
    }

    fn summary(&self, ui: &mut egui::Ui) {
        let b = &self.book;
        ui.add(egui::Label::new(view::head(&b.title, 34.)).wrap());
        if let Some(subtitle) = b.fields.get("Subtitulo") {
            ui.add(egui::Label::new(RichText::new(subtitle).size(18.)).wrap());
        }
        if !b.author.is_empty() {
            let author = b.author.replace(" · ", "; ");
            ui.add(egui::Label::new(view::strong(author, 17.)).wrap());
        }
        let edition = [&b.publisher, &b.year]
            .into_iter()
            .filter(|s| !s.is_empty())
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        if !edition.is_empty() {
            ui.add(egui::Label::new(RichText::new(edition).color(view::MUTED)).wrap());
        }
        if !b.isbn.is_empty() {
            let isbn = RichText::new(format!("ISBN {}", b.isbn)).color(view::MUTED);
            ui.add(egui::Label::new(isbn).selectable(true));
        }
        ui.horizontal_wrapped(|ui| {
            for source in &b.sources {
                view::source_tag(ui, source);
            }
        });
    }

    fn field(&self, ui: &mut egui::Ui, key: &str, value: &str) {
        let raw = self.book.original.as_ref().and_then(|r| r.get(key));
        // ABIES stores the call number as a small object. Plain values fit in one line.
        let simple = raw.and_then(|r| r.as_object()).and_then(|map| {
            map.values()
                .map(|v| match v {
                    serde_json::Value::String(s) => Some(s.trim().to_owned()),
                    serde_json::Value::Number(n) => Some(n.to_string()),
                    serde_json::Value::Null => Some(String::new()),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()
        });
        if let Some(parts) = simple {
            let parts: Vec<_> = parts.into_iter().filter(|s| !s.is_empty()).collect();
            line(ui, key, &parts.join(" "));
            return;
        }
        match raw {
            Some(raw) if raw.is_array() || raw.is_object() => nested(ui, key, raw),
            _ => line(ui, key, value),
        }
    }

    fn sections(&self, ui: &mut egui::Ui) {
        let b = &self.book;
        let title = |ui: &mut egui::Ui, text: &str| {
            ui.add_space(28.);
            ui.label(view::head(text, 20.));
            view::ink_rule(ui);
        };
        if let Some(text) = b.fields.get("Sinopsis") {
            title(ui, "Sinopsis");
            ui.add(
                egui::Label::new(RichText::new(text).size(16.).line_height(Some(25.)))
                    .wrap()
                    .selectable(true),
            );
        }
        for (name, keys) in SECTIONS {
            let present: Vec<_> = keys
                .iter()
                .filter_map(|k| Some((*k, b.fields.get(*k).filter(|v| !v.trim().is_empty())?)))
                .collect();
            if !present.is_empty() {
                title(ui, name);
                for (key, value) in present {
                    self.field(ui, key, value);
                }
            }
        }
        let known = |key: &str| {
            matches!(key, "Sinopsis" | "Subtitulo")
                || SECTIONS.iter().any(|(_, keys)| keys.contains(&key))
        };
        let rest: Vec<_> = b
            .fields
            .iter()
            .filter(|(k, v)| !known(k) && !v.trim().is_empty())
            .collect();
        if !rest.is_empty() {
            title(ui, "Otros datos");
            for (key, value) in rest {
                self.field(ui, key, value);
            }
        }
        if let Some(map) = b.original.as_ref().and_then(|v| v.as_object()) {
            ui.add_space(28.);
            ui.collapsing(format!("Registro original ({} campos)", map.len()), |ui| {
                for (k, v) in map {
                    nested(ui, k, v);
                }
            });
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, covers: &mut Covers) -> Action {
        let mut action = self.poll();
        let back = match self.origin {
            Origin::Shelf(_) => "Volver a Mis libros",
            Origin::Result(_) => "Volver a los resultados",
        };
        if ui.button(back).clicked() {
            action = Action::Close;
        }
        ui.add_space(16.);
        let area = ui.available_rect_before_wrap();
        let side = 252.; // Fits the longest action in one line.
        let left = egui::Rect::from_min_size(area.min, vec2(side, area.height()));
        let right = egui::Rect::from_min_max(egui::pos2(left.right() + 48., area.top()), area.max);
        let id = (&self.book.title, &self.book.isbn, self.book.local_id);
        let id = egui::Id::unique(id);
        // The cover and its actions stay in view while the record scrolls.
        ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| {
            egui::ScrollArea::vertical()
                .id_salt(id.with("side"))
                .auto_shrink(false)
                .show(ui, |ui| {
                    let clicked = self.side(ui, covers);
                    if !matches!(clicked, Action::None) {
                        action = clicked;
                    }
                });
        });
        ui.scope_builder(egui::UiBuilder::new().max_rect(right), |ui| {
            egui::ScrollArea::vertical()
                .id_salt(id.with("record"))
                .auto_shrink(false)
                .show(ui, |ui| {
                    // A line of text longer than this is hard to follow.
                    ui.set_max_width((ui.available_width() - 12.).min(700.));
                    self.summary(ui);
                    self.sections(ui);
                    ui.add_space(24.);
                });
        });
        action
    }
}
