#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod bne;
mod catalog;
mod covers;
mod details;
mod library;
mod local;
mod scanner;
mod search;
mod spain;
mod store;
mod sync;
mod view;

use catalog::Query;
use eframe::egui::{self, Color32, vec2};
use library::{Book, Library};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use view::*;

fn choose_file() -> Option<std::path::PathBuf> {
    rfd::FileDialog::new()
        .add_filter("JSON", &["json"])
        .pick_file()
}
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1060.0, 740.0])
            .with_min_inner_size([800.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Mi biblioteca",
        options,
        Box::new(|cc| {
            view::install(&cc.egui_ctx);
            let dir = eframe::storage_dir("Mi biblioteca")
                .ok_or("No se pudo acceder al directorio de datos")?;
            let mut db = store::Store::open(dir).map_err(|e| e.to_string())?;
            let mut migration_error = None;
            let (index, library) = if db.revision == 0 {
                let legacy: Library = cc
                    .storage
                    .map(|s| eframe::try_get_value(s, eframe::APP_KEY))
                    .transpose()?
                    .flatten()
                    .unwrap_or_default();
                let index = local::Index::restore().unwrap_or_else(|_| {
                    migration_error=Some("El catálogo anterior no está disponible. Selecciona Datos y copias → Importar catálogo ABIES.");
                    local::Index::default()
                });
                db.save(&index, &legacy, true).map_err(|e| e.to_string())?;
                (index, legacy)
            } else {
                db.load().map_err(|e| e.to_string())?
            };
            let mut app = Bookshelf {
                error: migration_error,
                index,
                library,
                ..Default::default()
            };
            app.refresh();
            if db.backup(&app.index, &app.library, false).is_err() {
                app.error =
                    Some("No se pudo crear la copia JSON. Comprueba el espacio disponible.");
            }
            app.cloud.init(&db);
            let auto = db.sync_value("covers").ok().flatten().as_deref() == Some("1");
            app.covers.init(db.dir.join("portadas"), auto);
            app.db = Some(db);
            Ok(Box::new(app))
        }),
    )
}

#[derive(Default)]
enum Page {
    #[default]
    Shelf,
    Manual(Book),
    Results(Vec<Book>),
    Searching(Receiver<Result<search::Results, &'static str>>),
    Scanning {
        events: Receiver<scanner::Event>,
        camera: bool,
        preview: Option<egui::TextureHandle>,
    },
}

#[derive(Default)]
struct Bookshelf {
    library: Library,
    db: Option<store::Store>,
    cloud: sync::Cloud,
    restore: Option<(local::Index, Library)>,
    notice: String,
    blocked: bool,
    query: String,
    page: Page,
    error: Option<&'static str>,
    dirty: bool,
    removed: Option<(usize, Book)>,
    focus: bool,
    spain: bool,
    index: local::Index,
    details: Option<details::Details>,
    covers: covers::Covers,
    visible: usize,
    new_book: bool,
    filter: String,
    matches: Vec<usize>,
    read: usize,
}

impl eframe::App for Bookshelf {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if let Some(db) = &self.db
            && !self.blocked
        {
            self.cloud.tick(ui.ctx(), db, &self.index);
        }
        self.poll(ui.ctx());
        if matches!(self.page, Page::Scanning { .. }) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(75));
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) && self.details.take().is_none() {
            self.home();
        }
        self.covers.poll(ui.ctx());
        // The shelf stops growing at 1240 points. Margins are stored in one byte.
        let gutter = ((ui.available_width() - 1240.) / 2.).clamp(32., 127.) as i8;
        egui::Panel::top("bar")
            .exact_size(BAR_HEIGHT)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(PAPER)
                    .inner_margin(egui::Margin::symmetric(gutter, 0)),
            )
            .show(ui, |ui| self.bar(ui));
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(PAPER)
                    .inner_margin(egui::Margin::symmetric(gutter, 24)),
            )
            .show(ui, |ui| {
                if self.blocked {
                    ui.label("La escritura en SQLite ha fallado. Cierra y vuelve a abrir la aplicación para recuperar la última versión guardada.");
                    return;
                }
                if self.details.is_some() {
                    self.show_details(ui);
                    return;
                }
                self.toolbar(ui);
                if let Some(message) = self.error {
                    ui.colored_label(ALERT, message);
                }
                ui.add_space(8.);
                egui::ScrollArea::vertical()
                    .id_salt((
                        self.new_book,
                        std::mem::discriminant(&self.page),
                        self.matches.len(),
                    ))
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        self.content(ui);
                    });
            });
        if self.dirty {
            self.commit(false);
            ui.ctx().request_repaint();
        }
        if let Some((index, lib)) = &self.restore {
            let mut action = 0;
            let response=egui::Modal::new(egui::Id::unique("restore-confirm")).show(ui.ctx(),|ui|{
                ui.set_width(360.);
                ui.heading("Sustituir la biblioteca local");
                ui.label(format!("Se cargarán {} registros ABIES y {} libros añadidos. Se conservará una copia del estado anterior y se actualizará el móvil si está conectado.",index.len(),lib.books.len()));
                ui.horizontal(|ui|{
                    if ui.button("Cancelar").clicked(){action=1;}
                    if ui.button("Guardar copia y continuar").clicked(){action=2;}
                });
            });
            if response.should_close() {
                action = 1;
            }
            if action == 2 {
                if self
                    .db
                    .as_ref()
                    .unwrap()
                    .backup(&self.index, &self.library, true)
                    .is_ok()
                {
                    (self.index, self.library) = self.restore.take().unwrap();
                    self.filter.clear();
                    self.removed = None;
                    self.refresh();
                    self.home();
                    self.commit(true);
                } else {
                    self.restore = None;
                    self.error =
                        Some("No se pudo guardar la copia previa. Se canceló la operación.");
                }
            } else if action == 1 {
                self.restore = None;
            }
        }
    }
}

impl Bookshelf {
    fn commit(&mut self, replace: bool) {
        self.dirty = false;
        let db = self.db.as_mut().unwrap();
        if db.save(&self.index, &self.library, replace).is_err() {
            self.blocked = true;
            return;
        }
        if db.backup(&self.index, &self.library, false).is_err() {
            self.error = Some("Guardado en SQLite. Error al escribir la copia diaria.");
        }
        self.cloud.changed();
    }

    fn refresh(&mut self) {
        self.index.merge(&self.library);
        self.read = self.index.items.iter().filter(|r| r.book.read).count();
        self.filter_shelf();
    }

    fn filter_shelf(&mut self) {
        self.visible = 25;
        self.matches = if self.filter.trim().is_empty() {
            (0..self.index.len()).collect()
        } else {
            let query =
                Query::parse(&self.filter).unwrap_or_else(|_| Query::Title(self.filter.clone()));
            self.index.find(&query)
        };
    }

    fn switch(&mut self, new_book: bool) {
        self.new_book = new_book;
        self.home();
        if !new_book {
            self.filter_shelf();
        }
    }

    fn home(&mut self) {
        self.page = Page::Shelf;
        self.query.clear();
        self.error = None;
        self.focus = true;
    }

    fn search(&mut self, ctx: &egui::Context) {
        self.page = Page::Shelf;
        self.error = None;
        let query = match Query::parse(&self.query) {
            Ok(q) => q,
            Err(e) => {
                self.error = Some(e);
                return;
            }
        };
        self.lookup(ctx, query);
    }

    fn lookup(&mut self, ctx: &egui::Context, query: Query) {
        self.spain = matches!(&query, Query::Spain(_));
        self.error = None;
        self.visible = 25;
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(search::lookup(query));
            ctx.request_repaint();
        });
        self.page = Page::Searching(rx);
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let error = match &mut self.page {
            Page::Searching(rx) => match rx.try_recv() {
                Ok(Ok(result)) => {
                    self.error = result.warning;
                    self.page = Page::Results(result.books);
                    return;
                }
                Ok(Err(message)) => message,
                Err(TryRecvError::Disconnected) => {
                    "La búsqueda se interrumpió. Vuelve a intentarlo."
                }
                Err(TryRecvError::Empty) => return,
            },
            Page::Scanning {
                events, preview, ..
            } => match events.try_recv() {
                Ok(scanner::Event::Opening) => return,
                Ok(scanner::Event::Preview(image)) => {
                    if let Some(texture) = preview {
                        texture.set(image, egui::TextureOptions::LINEAR);
                    } else {
                        *preview =
                            Some(ctx.load_texture("camera", image, egui::TextureOptions::LINEAR));
                    }
                    return;
                }
                Ok(scanner::Event::Done(Ok(code))) => {
                    self.new_book = true;
                    self.query = code;
                    self.search(ctx);
                    return;
                }
                Ok(scanner::Event::Done(Err(message))) => message,
                Err(TryRecvError::Disconnected) => {
                    "No se pudo leer el código. Prueba con otra foto o con el ISBN."
                }
                Err(TryRecvError::Empty) => return,
            },
            _ => return,
        };
        self.error = Some(error);
        self.page = Page::Shelf;
    }

    fn bar(&mut self, ui: &mut egui::Ui) {
        let r = ui.max_rect();
        ui.painter()
            .hline(r.x_range(), r.bottom() - 0.5, egui::Stroke::new(1., INK));
        ui.horizontal_centered(|ui| {
            ui.label(head("Mi biblioteca", 20.));
            ui.add_space(24.);
            ui.spacing_mut().item_spacing.x = 20.;
            for (new, label) in [(false, "Mis libros"), (true, "Buscar libro nuevo")] {
                if tab(ui, label, self.new_book == new)
                    && (self.new_book != new || self.details.is_some())
                {
                    self.details = None;
                    if self.new_book != new {
                        self.switch(new);
                    }
                }
            }
            ui.spacing_mut().item_spacing.x = 10.;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.blocked {
                    return;
                }
                if ui.button("Sincronizar móvil").clicked() {
                    self.cloud.open = true;
                }
                self.data_menu(ui);
            });
        });
    }

    fn data_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("Datos y copias", |ui| {
            if ui.button("Importar catálogo ABIES").clicked() {
                ui.close();
                if let Some(path) = choose_file() {
                    match local::Index::open(&path) {
                        Ok(index) => self.restore = Some((index, self.library.clone())),
                        Err(e) => self.error = Some(e),
                    }
                }
            }
            if ui.button("Exportar copia JSON").clicked() {
                ui.close();
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("mi-biblioteca.json")
                    .add_filter("JSON", &["json"])
                    .save_file()
                {
                    if path.extension().is_none_or(|e| e != "json") || path == self.index.path {
                        self.error = Some("Elige otro archivo con extensión .json.");
                    } else if let Some(db) = &self.db {
                        if db.export(&self.index, &self.library, &path).is_ok() {
                            self.notice = "Copia exportada".into();
                        } else {
                            self.error = Some("No se pudo exportar la copia.");
                        }
                    }
                }
            }
            if ui.button("Restaurar copia JSON").clicked() {
                ui.close();
                if let Some(path) = choose_file() {
                    match store::Backup::read(&path).and_then(|b| b.unpack()) {
                        Ok(data) => self.restore = Some(data),
                        Err(_) => self.error = Some("No es una copia válida de Mi biblioteca."),
                    }
                }
            }
            if let Some(db) = &self.db {
                ui.separator();
                ui.label("SQLite y copias diarias");
                ui.label(db.dir.display().to_string());
                if ui.button("Abrir carpeta de copias").clicked() {
                    ui.close();
                    #[cfg(target_os = "macos")]
                    let cmd = "open";
                    #[cfg(windows)]
                    let cmd = "explorer";
                    let _ = std::process::Command::new(cmd)
                        .arg(db.dir.join("copias"))
                        .spawn();
                }
            }
        });
    }

    fn show_details(&mut self, ui: &mut egui::Ui) {
        use details::{Action, Origin};
        let Some(d) = &mut self.details else {
            return;
        };
        let origin = d.origin;
        match (d.show(ui, &mut self.covers), origin) {
            (Action::None, _) => {}
            (Action::Close, _) => self.details = None,
            (Action::Read(read), Origin::Shelf(i)) => self.set_read(i, read),
            (Action::Remove, Origin::Shelf(i)) => {
                self.details = None;
                if let Some(saved) = self.index.items[i].saved {
                    self.removed = Some((saved, self.library.books.remove(saved)));
                    self.dirty = true;
                    self.refresh();
                }
            }
            (Action::Enriched(book), Origin::Shelf(i)) => {
                self.index.enrich(&mut self.library, i, &book);
                self.dirty = true;
            }
            (Action::Enriched(book), Origin::Result(i)) => {
                if let Page::Results(books) = &mut self.page
                    && let Some(result) = books.get_mut(i)
                {
                    result.absorb(&book);
                }
            }
            _ => {}
        }
    }

    fn set_read(&mut self, i: usize, read: bool) {
        if read == self.index.items[i].book.read {
            return;
        }
        if read {
            self.read += 1;
        } else {
            self.read -= 1;
        }
        self.index.set_read(&mut self.library, i, read);
        self.dirty = true;
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        for text in [&self.notice, &self.cloud.status] {
            if !text.is_empty() {
                ui.label(note(text));
            }
        }
        if self.new_book {
            ui.label(head("Buscar libro nuevo", 32.));
        } else {
            shelf_head(ui, self.index.len(), self.read);
        }
        if !self.new_book {
            ui.horizontal(|ui| {
                let field = ui.add_sized(
                    [ui.available_width() - 104., 42.],
                    egui::TextEdit::singleline(&mut self.filter)
                        .id_salt("my-books")
                        .hint_text("Filtrar por título, autor, editorial o ISBN")
                        .font(egui::FontId::proportional(16.))
                        .margin(10)
                        .char_limit(240),
                );
                if std::mem::take(&mut self.focus) {
                    field.request_focus();
                }
                let clear = ui
                    .add_enabled(
                        !self.filter.is_empty(),
                        egui::Button::new("Limpiar").min_size(vec2(92., 42.)),
                    )
                    .clicked();
                if clear {
                    self.filter.clear();
                }
                if field.changed() || clear {
                    self.filter_shelf();
                }
            });
            ui.horizontal_wrapped(|ui| {
                if !self.filter.is_empty() {
                    let n = self.matches.len();
                    let noun = if n == 1 { "resultado" } else { "resultados" };
                    ui.label(strong(format!("{n} {noun}"), 15.));
                }
                if ui.checkbox(&mut self.covers.auto, "Mostrar portadas de Open Library")
                    .on_hover_text("Envía a Open Library el ISBN de los libros que aparecen en pantalla y guarda las portadas en este equipo")
                    .changed()
                    && let Some(db) = &self.db
                    && db
                        .put_sync("covers", if self.covers.auto { "1" } else { "0" })
                        .is_err()
                {
                    self.error = Some("No se pudo guardar la preferencia de portadas.");
                }
            });
            return;
        }
        if matches!(self.page, Page::Scanning { .. } | Page::Manual(_)) {
            return;
        }
        let busy = matches!(self.page, Page::Scanning { .. } | Page::Searching(_));
        ui.add_enabled_ui(!busy, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Buscar en");
                source_tag(ui, "BNE");
                source_tag(ui, "Open Library");
            });
            ui.horizontal(|ui| {
                let field = ui.add_sized(
                    [ui.available_width() - 122., 42.],
                    egui::TextEdit::singleline(&mut self.query)
                        .id_salt("lookup")
                        .hint_text("Título o ISBN de un libro nuevo")
                        .char_limit(240)
                        .font(egui::FontId::proportional(16.))
                        .margin(10),
                );
                if std::mem::take(&mut self.focus) {
                    field.request_focus();
                }
                if field.changed() {
                    self.error = None;
                    self.page = Page::Shelf;
                }
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if primary(ui, "Buscar", 110., 42.) || enter {
                    self.search(ui.ctx());
                }
            });
            ui.horizontal(|ui| {
                if secondary(ui, "Escanear", Icon::Camera)
                    .on_hover_text("Leer un código de barras con la cámara")
                    .clicked()
                {
                    self.error = None;
                    self.page = Page::Scanning {
                        events: scanner::camera(ui.ctx().clone()),
                        camera: true,
                        preview: None,
                    };
                }
                if secondary(ui, "Abrir foto", Icon::Photo)
                    .on_hover_text("Leer un código de barras de una imagen")
                    .clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("Foto del código", &["jpg", "jpeg", "png", "webp"])
                        .pick_file()
                {
                    self.error = None;
                    let ctx = ui.ctx().clone();
                    let (tx, rx) = mpsc::channel();
                    std::thread::spawn(move || {
                        let _ = tx.send(scanner::Event::Done(scanner::photo(&path)));
                        ctx.request_repaint();
                    });
                    self.page = Page::Scanning {
                        events: rx,
                        camera: false,
                        preview: None,
                    };
                }
                if secondary(ui, "Añadir a mano", Icon::Plus).clicked() {
                    let draft = Query::parse(&self.query)
                        .map(|q| q.draft())
                        .unwrap_or_default();
                    self.page = Page::Manual(draft);
                    self.error = None;
                }
            });
        });
    }

    fn add(&mut self, mut book: Book) {
        if let Err(message) = book.prepare() {
            self.error = Some(message);
            return;
        }
        if self.index.contains(&book) {
            self.error = Some("Este libro ya está en Mis libros.");
            return;
        }
        if book.sources.is_empty() {
            book.sources.push("Manual".into());
        }
        book.fields.retain(|_, s| !s.trim().is_empty());
        match self.library.add(book) {
            Ok(()) => {
                self.dirty = true;
                self.removed = None;
                self.filter.clear();
                self.refresh();
                self.switch(false);
            }
            Err(e) => self.error = Some(e),
        }
    }

    fn content(&mut self, ui: &mut egui::Ui) {
        if self.new_book
            && !matches!(self.page, Page::Scanning { .. } | Page::Manual(_))
            && let Ok(q @ Query::Isbn(_)) = Query::parse(&self.query)
            && let Some(&i) = self.index.find(&q).first()
        {
            let title = &self.index.items[i].book.title;
            ui.label(strong(
                format!("Este ISBN ya está en Mis libros: {title}"),
                15.,
            ));
            if ui.button("Ver en Mis libros").clicked() {
                self.filter = self.query.clone();
                self.switch(false);
                return;
            }
        }
        if matches!(self.page, Page::Shelf) {
            if self.new_book {
                empty(
                    ui,
                    "Busca un libro para añadirlo",
                    "Escribe un título o un ISBN, escanea el código o abre una foto.",
                );
            } else {
                self.shelf(ui);
            }
            return;
        }
        let title = match &self.page {
            Page::Manual(book) if !book.sources.is_empty() => "Completar ficha",
            Page::Manual(_) => "Añadir a mano",
            Page::Results(_) if self.spain => "Resultados de ISBN España",
            Page::Searching(_) if self.spain => "Buscando en ISBN España…",
            Page::Results(_) => "Resultados de los catálogos",
            Page::Searching(_) => "Consultando BNE y Open Library…",
            Page::Scanning { camera: true, .. } => "Escanear ISBN",
            _ => "Leyendo la foto…",
        };
        let mut cancel = false;
        ui.add_space(8.);
        ui.horizontal(|ui| {
            heading(ui, title);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                cancel = ui.button("Cancelar").clicked();
            });
        });
        if cancel {
            self.home();
            return;
        }
        let mut selected = None;
        let mut draft = None;
        let mut spain_lookup = None;
        match &mut self.page {
            Page::Manual(book) => {
                let mut area = ui.available_rect_before_wrap();
                area.set_width(area.width().min(720.));
                ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
                    for (field, label) in [
                        (&mut book.title, "Título"),
                        (&mut book.author, "Autoría (opcional)"),
                        (&mut book.isbn, "ISBN (opcional)"),
                        (&mut book.publisher, "Editorial"),
                        (&mut book.year, "Año"),
                    ] {
                        ui.label(strong(label, 14.));
                        ui.add(
                            egui::TextEdit::singleline(field)
                                .char_limit(240)
                                .desired_width(f32::INFINITY)
                                .margin(10),
                        );
                        ui.add_space(6.);
                    }
                    ui.collapsing("Más datos del libro y del ejemplar", |ui| {
                        ui.label(strong("Sinopsis", 14.));
                        ui.add(
                            egui::TextEdit::multiline(
                                book.fields.entry("Sinopsis".into()).or_default(),
                            )
                            .desired_width(f32::INFINITY)
                            .desired_rows(4)
                            .margin(10)
                            .char_limit(5000),
                        );
                        let keys = [
                            "Subtitulo",
                            "Título original",
                            "Lengua original",
                            "Colaboradores",
                            "Serie",
                            "Género",
                            "Páginas",
                            "Encuadernación",
                            "Colección",
                            "NúmeroColección",
                            "Edición",
                            "LugarEdición",
                            "País",
                            "Lengua",
                            "DepósitoLegal",
                            "Extensión",
                            "Dimensiones",
                            "TipoFondo",
                            "TipoEjemplar",
                            "Signatura",
                            "NumeroRegistro",
                            "CódigoEjemplar",
                            "Ubicación",
                            "Procedencia",
                            "Notas",
                            "NotasEjemplar",
                            "RestoPortada",
                            "Autores",
                            "CaracterísticasFísicas",
                            "CodigoPaís",
                            "CodigoLengua",
                            "ISBN2",
                            "ISBNEjemplar",
                            "Descriptores",
                            "CDUs",
                            "Aplicaciones",
                            "Fecha",
                            "CódigoExterno",
                            "CódigoLocal",
                            "Lote",
                            "Importe",
                            "Moneda",
                        ];
                        for pair in keys.chunks(2) {
                            ui.columns(2, |columns| {
                                for (ui, key) in columns.iter_mut().zip(pair) {
                                    ui.label(strong(details::label(key), 14.));
                                    let value = book.fields.entry((*key).into()).or_default();
                                    ui.add(
                                        egui::TextEdit::singleline(value)
                                            .desired_width(f32::INFINITY)
                                            .margin(10)
                                            .char_limit(500),
                                    );
                                }
                            });
                        }
                    });
                    if primary(ui, "Guardar libro", 150., 42.) {
                        selected = Some(book.clone());
                    }
                });
            }
            Page::Results(books) => {
                if books.is_empty() {
                    ui.label("Sin resultados. Prueba con otro título o usa «Añadir a mano».");
                    if !self.spain
                        && let Ok(Query::Isbn(code)) = Query::parse(&self.query)
                        && primary(ui, "Buscar en ISBN España", 210., 42.)
                    {
                        spain_lookup = Some(Query::Spain(code));
                    }
                }
                if !books.is_empty() {
                    ui.label(if books.len() == 1 {
                        "1 resultado".into()
                    } else {
                        format!("{} resultados", books.len())
                    });
                    ink_rule(ui);
                }
                for (i, book) in books.iter().take(self.visible).enumerate() {
                    let saved = self.index.contains(book);
                    // A cover ID means that the result already comes from Open Library.
                    let texture = self.covers.texture(ui.ctx(), book, book.cover_id.is_some());
                    if book_row(ui, book, texture.as_ref(), |ui| {
                        ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                            ui.add_enabled_ui(!saved, |ui| {
                                let label = if saved { "Ya guardado" } else { "Guardar" };
                                let button = egui::Button::new(strong(label, 14.5))
                                    .min_size(vec2(120., 38.));
                                if ui.add(button).clicked() {
                                    selected = Some(book.clone());
                                }
                            });
                            if !saved && ui.link("Completar ficha").clicked() {
                                draft = Some(book.clone());
                            }
                        });
                    }) {
                        self.details = Some(details::Details::new(
                            ui.ctx(),
                            book,
                            details::Origin::Result(i),
                            false,
                        ));
                    }
                }
                if books.len() > self.visible && ui.button("Mostrar más").clicked() {
                    self.visible += 25;
                }
            }
            Page::Searching(_) => {
                ui.spinner();
            }
            Page::Scanning {
                camera, preview, ..
            } => {
                if *camera {
                    ui.label(
                        "Centra las barras en el recuadro. Si se ven borrosas, aleja un poco el libro.",
                    );
                }
                ui.vertical_centered(|ui| {
                    if let Some(texture) = preview {
                        let rect = ui
                            .add(
                                egui::Image::new(&*texture)
                                    .max_width(ui.available_width())
                                    .corner_radius(8),
                            )
                            .rect;
                        let guide = egui::Rect::from_center_size(
                            rect.center(),
                            rect.size() * vec2(0.7, 0.38),
                        );
                        ui.painter().rect_stroke(
                            guide,
                            8,
                            egui::Stroke::new(2., Color32::WHITE),
                            egui::StrokeKind::Inside,
                        );
                    } else {
                        ui.spinner();
                        ui.label(if *camera {
                            "Abriendo cámara…"
                        } else {
                            "Procesando foto…"
                        });
                    }
                });
            }
            Page::Shelf => {}
        }
        if let Some(book) = draft {
            self.page = Page::Manual(book);
            self.error = None;
        }
        if let Some(query) = spain_lookup {
            self.lookup(ui.ctx(), query);
        }
        if let Some(book) = selected {
            self.add(book);
        }
    }

    fn shelf(&mut self, ui: &mut egui::Ui) {
        if let Some((index, book)) = self.removed.take() {
            let mut undo = false;
            ui.horizontal(|ui| {
                ui.label("Libro quitado");
                undo = ui.button("Deshacer").clicked();
            });
            if undo {
                self.library
                    .books
                    .insert(index.min(self.library.books.len()), book);
                self.dirty = true;
                self.refresh();
            } else {
                self.removed = Some((index, book));
            }
        }
        if self.index.len() == 0 {
            empty(
                ui,
                "Tu primer libro",
                "Abre «Buscar libro nuevo» o importa un JSON en «Datos y copias».",
            );
            return;
        }
        if self.matches.is_empty() {
            ui.label("No hay ningún libro guardado con esos datos.");
            if primary(ui, "Buscar como libro nuevo", 226., 42.) {
                self.switch(true);
                self.query = self.filter.clone();
                self.search(ui.ctx());
            }
            return;
        }
        // Only the visible rows are painted, so thousands of books scroll smoothly.
        let shelf = Shelf::new(ui.available_width() - 10.); // Room for the scroll bar.
        let (columns, step) = (shelf.columns, shelf.cell.y);
        let rows = self.matches.len().div_ceil(columns);
        let (area, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), rows as f32 * step),
            egui::Sense::hover(),
        );
        let clip = ui.clip_rect();
        let first = ((clip.top() - area.top()) / step).max(0.) as usize;
        let last = (((clip.bottom() - area.top()) / step).max(0.).ceil() as usize).min(rows);
        for n in first * columns..(last * columns).min(self.matches.len()) {
            let i = self.matches[n];
            let place = vec2(
                (n % columns) as f32 * shelf.cell.x,
                (n / columns) as f32 * step,
            );
            let r = egui::Rect::from_min_size(area.min + place, shelf.cell);
            let record = &self.index.items[i];
            let mut read = record.book.read;
            let texture = self
                .covers
                .texture(ui.ctx(), &record.book, self.covers.auto);
            let id = ui.scope_id().with(("book", i));
            if on_shelf(ui, r, id, &record.book, texture.as_ref(), &mut read) {
                self.details = Some(details::Details::new(
                    ui.ctx(),
                    &record.book,
                    details::Origin::Shelf(i),
                    record.saved.is_some(),
                ));
            }
            self.set_read(i, read);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shelf_is_separate_and_prevents_duplicates() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("books.json");
        let data = r#"[{"ID":1,"Titulo":"El árbol","ISBN":"0306406152"},{"ID":2,"Titulo":"El árbol","ISBN":"0306406152"}]"#;
        std::fs::write(&path, data).unwrap();
        let mut app = Bookshelf {
            index: local::Index::open(&path).unwrap(),
            ..Default::default()
        };
        app.refresh();
        assert_eq!(app.matches.len(), 2);
        app.filter = "arbol".into();
        app.filter_shelf();
        app.switch(true);
        assert!(app.query.is_empty());
        app.add(Book {
            title: "Otro nombre".into(),
            isbn: "9780306406157".into(),
            ..Default::default()
        });
        assert!(app.error.is_some() && app.library.books.is_empty());
        app.add(Book {
            title: "Otro libro".into(),
            ..Default::default()
        });
        assert!(!app.new_book);
        assert_eq!(app.matches.len(), 3);
        app.filter = "otro".into();
        app.filter_shelf();
        assert_eq!(app.matches, vec![0]);
        app.index.set_read(&mut app.library, 2, true);
        app.library = ron::from_str(&ron::to_string(&app.library).unwrap()).unwrap();
        app.refresh();
        assert!(!app.index.items[1].book.read);
        assert!(app.index.items[2].book.read);
        assert_eq!(app.read, 1);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), data);
        app.index = local::Index::default();
        app.refresh();
        assert_eq!(app.index.len(), 1);
    }

    #[test]
    #[ignore = "Consulta real a la BNE tras recibir el ISBN del escáner"]
    fn live_scan_routes_to_external_catalog() {
        let (tx, rx) = mpsc::channel();
        let mut app = Bookshelf {
            new_book: true,
            page: Page::Scanning {
                events: rx,
                camera: true,
                preview: None,
            },
            ..Default::default()
        };
        tx.send(scanner::Event::Done(Ok("9788478886500".into())))
            .unwrap();
        let ctx = egui::Context::default();
        app.poll(&ctx);
        assert!(matches!(app.page, Page::Searching(_)));
        let t = std::time::Instant::now();
        while matches!(app.page, Page::Searching(_)) && t.elapsed().as_secs() < 16 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            app.poll(&ctx);
        }
        let Page::Results(books) = &app.page else {
            panic!("No hubo resultados {:?}", app.error)
        };
        let book = books
            .iter()
            .find(|b| b.title.contains("Balzac"))
            .unwrap()
            .clone();
        assert!(
            books
                .iter()
                .any(|b| b.sources.iter().any(|s| s == "Open Library"))
        );
        assert!(books.iter().any(|b| b.sources.iter().any(|s| s == "BNE")));
        let merged = books
            .iter()
            .find(|b| b.sources.len() == 2)
            .expect("Falta la coincidencia entre fuentes");
        assert!(merged.cover_id.is_some());
        assert!(merged.fields.contains_key("ID BNE"));
        assert!(merged.fields.contains_key("Páginas"));
        app.add(book);
        let saved: Library = ron::from_str(&ron::to_string(&app.library).unwrap()).unwrap();
        assert_eq!(saved.books[0].fields, app.library.books[0].fields);
        assert!(!app.new_book);
        assert_eq!(app.index.items[0].book.isbn, "9788478886500");
    }

    #[test]
    fn switching_to_my_books_cancels_the_scan() {
        let (tx, rx) = mpsc::channel();
        let mut app = Bookshelf {
            new_book: true,
            page: Page::Scanning {
                events: rx,
                camera: true,
                preview: None,
            },
            ..Default::default()
        };
        app.switch(false);
        assert!(tx.send(scanner::Event::Opening).is_err());
        assert!(matches!(app.page, Page::Shelf));
    }
}
