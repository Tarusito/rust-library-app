#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod bne;
mod catalog;
mod library;
mod local;
mod scanner;
mod spain;
mod view;

use catalog::Query;
use eframe::egui::{self, Color32, vec2};
use library::{Book, Library};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use view::*;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([740.0, 620.0])
            .with_min_inner_size([520.0, 430.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Mi biblioteca",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_theme(egui::Theme::Light);
            let library = cc
                .storage
                .map(|s| eframe::try_get_value(s, eframe::APP_KEY))
                .transpose()?
                .flatten()
                .unwrap_or_default();
            let (index, error) = match local::Index::restore() {
                Ok(index) => (index, None),
                Err(message) => (local::Index::default(), Some(message)),
            };
            let source = if index.len() > 0 || error.is_some() {
                Source::Local
            } else {
                Source::Bne
            };
            Ok(Box::new(Bookshelf {
                index,
                source,
                error,
                library,
                ..Default::default()
            }))
        }),
    )
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Source {
    Local,
    #[default]
    Bne,
    Open,
}
impl Source {
    fn name(self) -> &'static str {
        match self {
            Self::Local => "Mi JSON",
            Self::Bne => "BNE",
            Self::Open => "Open Library",
        }
    }
}

#[derive(Default)]
enum Page {
    #[default]
    Shelf,
    Manual(Book),
    Results(Vec<Book>),
    Searching(Receiver<Result<Vec<Book>, &'static str>>),
    Scanning {
        events: Receiver<scanner::Event>,
        camera: bool,
        preview: Option<egui::TextureHandle>,
    },
}

#[derive(Default)]
struct Bookshelf {
    library: Library,
    query: String,
    page: Page,
    error: Option<&'static str>,
    dirty: bool,
    removed: Option<(usize, Book)>,
    focus: bool,
    spain: bool,
    index: local::Index,
    source: Source,
    visible: usize,
}

impl eframe::App for Bookshelf {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, eframe::APP_KEY, &self.library);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.poll(ui.ctx());
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.home();
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(PAPER).inner_margin(24))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(10., 10.);
                ui.visuals_mut().override_text_color = Some(INK);
                ui.visuals_mut().selection.bg_fill = Color32::from_rgb(181, 224, 210);
                header(ui, &self.library);
                ui.add_space(6.);
                self.toolbar(ui);
                ui.add_space(5.);
                ui.separator();
                if let Some(message) = self.error {
                    ui.colored_label(Color32::from_rgb(156, 55, 34), message);
                }
                egui::ScrollArea::vertical()
                    .id_salt(std::mem::discriminant(&self.page))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        self.content(ui);
                    });
            });
        if self.dirty {
            if let Some(storage) = frame.storage_mut() {
                self.save(storage);
                storage.flush();
            } else {
                self.error = Some(
                    "El almacenamiento local no está disponible. Los cambios solo durarán esta sesión.",
                );
            }
            self.dirty = false;
        }
    }
}

impl Bookshelf {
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
        if self.source == Source::Local && !self.spain {
            if self.index.len() == 0 {
                self.error = Some("Elige el archivo JSON de tu catálogo.");
                return;
            }
            self.page = Page::Results(self.index.find(&query));
            return;
        }
        let use_bne = self.source == Source::Bne && !self.spain;
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(if use_bne {
                bne::search(query)
            } else {
                catalog::search(query)
            });
            ctx.request_repaint();
        });
        self.page = Page::Searching(rx);
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let error = match &mut self.page {
            Page::Searching(rx) => match rx.try_recv() {
                Ok(Ok(books)) => {
                    self.page = Page::Results(books);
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

    fn sources(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let old = self.source;
            for source in [Source::Local, Source::Bne, Source::Open] {
                let label = if source == Source::Local && self.index.len() > 0 {
                    format!("Mi JSON · {}", self.index.len())
                } else {
                    source.name().to_owned()
                };
                let response = ui.selectable_value(&mut self.source, source, label);
                if source == Source::Bne {
                    response.on_hover_text("Biblioteca Nacional de España");
                }
            }
            if self.source != old {
                self.error = None;
                if matches!(self.page, Page::Results(_)) {
                    self.search(ui.ctx());
                }
            }
            if self.index.len() == 0 {
                if ui.button("Elegir JSON").clicked() {
                    self.choose_json();
                }
            } else {
                ui.menu_button("Archivo", |ui| {
                    ui.label(
                        self.index
                            .path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy(),
                    );
                    if ui.button("Elegir JSON").clicked() {
                        ui.close();
                        self.choose_json();
                    }
                    if ui.button("Recargar").clicked() {
                        ui.close();
                        match local::Index::restore() {
                            Ok(index) => {
                                self.index = index;
                                self.source = Source::Local;
                                self.home();
                            }
                            Err(message) => self.error = Some(message),
                        }
                    }
                    if ui.button("Desvincular").clicked() {
                        ui.close();
                        match self.index.unlink() {
                            Ok(()) => {
                                self.source = Source::Bne;
                                self.home();
                            }
                            Err(message) => self.error = Some(message),
                        }
                    }
                });
            }
        });
    }

    fn choose_json(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Catálogo ABIES", &["json"])
            .pick_file()
        {
            match local::Index::link(&path) {
                Ok(index) => {
                    self.index = index;
                    self.source = Source::Local;
                    self.home();
                }
                Err(message) => self.error = Some(message),
            }
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        let busy = matches!(self.page, Page::Scanning { .. } | Page::Searching(_));
        ui.add_enabled_ui(!busy, |ui| {
            self.sources(ui);
            ui.horizontal(|ui| {
                let field = ui.add_sized(
                    [ui.available_width() - 108., 40.],
                    egui::TextEdit::singleline(&mut self.query)
                        .id_salt("lookup")
                        .hint_text(if self.source == Source::Local {
                            "Título, autor, editorial o ISBN"
                        } else {
                            "Título o ISBN"
                        })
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
                if primary(ui, "Buscar", 98., 40.) || enter {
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

    fn add(&mut self, book: Book) {
        match self.library.add(book) {
            Ok(()) => {
                self.dirty = true;
                self.removed = None;
                self.home();
            }
            Err(e) => self.error = Some(e),
        }
    }

    fn content(&mut self, ui: &mut egui::Ui) {
        if matches!(self.page, Page::Shelf) {
            self.shelf(ui);
            return;
        }
        let title = match &self.page {
            Page::Manual(_) => "Añadir a mano",
            Page::Results(_) if self.spain => "Resultados de ISBN España",
            Page::Results(_) if self.source == Source::Local => "Resultados de mi JSON",
            Page::Results(_) if self.source == Source::Bne => "Resultados de la BNE",
            Page::Searching(_) if self.source == Source::Bne => "Buscando en la BNE…",
            Page::Searching(_) if self.spain => "Buscando en ISBN España…",
            Page::Results(_) => "Resultados de Open Library",
            Page::Searching(_) => "Buscando en Open Library…",
            Page::Scanning { camera: true, .. } => "Escanear ISBN",
            _ => "Leyendo la foto…",
        };
        let mut cancel = false;
        ui.horizontal(|ui| {
            heading(ui, title);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                cancel = ui.button("Volver a mi lista").clicked();
            });
        });
        if cancel {
            self.home();
            return;
        }
        let mut selected = None;
        let mut spain_lookup = None;
        match &mut self.page {
            Page::Manual(book) => {
                for (field, label) in [
                    (&mut book.title, "Título"),
                    (&mut book.author, "Autoría (opcional)"),
                    (&mut book.isbn, "ISBN (opcional)"),
                ] {
                    ui.label(label);
                    ui.add(
                        egui::TextEdit::singleline(field)
                            .char_limit(240)
                            .desired_width(f32::INFINITY)
                            .margin(8),
                    );
                }
                if primary(ui, "Guardar libro", 130., 36.) {
                    selected = Some(book.clone());
                }
            }
            Page::Results(books) => {
                if books.is_empty() {
                    ui.label("Sin resultados. Prueba otro catálogo arriba o usa «Añadir a mano».");
                    if !self.spain
                        && let Ok(Query::Isbn(code)) = Query::parse(&self.query)
                        && primary(ui, "Buscar en ISBN España", 200., 36.)
                    {
                        spain_lookup = Some(Query::Spain(code));
                    }
                }
                if !books.is_empty() {
                    ui.label(format!("{} resultados", books.len()));
                }
                for book in books.iter().take(self.visible) {
                    let saved = self.library.contains(book);
                    book_row(ui, book, |ui| {
                        ui.add_enabled_ui(!saved, |ui| {
                            if primary(ui, if saved { "Guardado" } else { "Guardar" }, 90., 32.) {
                                selected = Some(book.clone());
                            }
                        });
                    });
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
                        "Centra el código de barras en horizontal, con todos los números visibles.",
                    );
                }
                ui.vertical_centered(|ui| {
                    if let Some(texture) = preview {
                        ui.add(
                            egui::Image::new(&*texture)
                                .max_width(ui.available_width())
                                .corner_radius(8),
                        );
                    } else {
                        ui.spinner();
                    }
                });
            }
            Page::Shelf => {}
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
            } else {
                self.removed = Some((index, book));
            }
        }
        if self.library.books.is_empty() {
            empty_shelf(ui);
            return;
        }
        heading(ui, "Mis libros");
        let mut remove = None;
        for (i, book) in self.library.books.iter_mut().enumerate() {
            let mut read = book.read;
            book_row(ui, book, |ui| {
                if ui.button("Quitar").clicked() {
                    remove = Some(i);
                }
                if ui.checkbox(&mut read, "Leído").changed() {
                    self.dirty = true;
                }
            });
            book.read = read;
        }
        if let Some(i) = remove {
            self.removed = Some((i, self.library.books.remove(i)));
            self.dirty = true;
        }
    }
}
