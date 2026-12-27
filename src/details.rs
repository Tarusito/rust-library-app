use crate::{
    catalog,
    library::{Book, isbn13},
    view,
};
use eframe::egui;
use std::sync::mpsc::{self, Receiver, TryRecvError};

type Download = Result<egui::ColorImage, &'static str>;
enum Cover {
    Idle,
    Waiting(Receiver<Download>),
    Ready(egui::TextureHandle),
    Failed(&'static str),
}
pub struct Details {
    book: Book,
    cover: Cover,
}

fn image_key(book: &Book) -> Option<String> {
    if let Some(id) = book.cover_id.filter(|&id| id > 0) {
        Some(format!("id/{id}"))
    } else {
        isbn13(&book.isbn).ok().map(|code| format!("isbn/{code}"))
    }
}

fn download(key: &str) -> Download {
    const FAIL: &str = "No se pudo cargar la portada de Open Library.";
    let mut res = catalog::client()
        .get(format!(
            "https://covers.openlibrary.org/b/{key}-M.jpg?default=false"
        ))
        .call()
        .map_err(|e| match e {
            ureq::Error::StatusCode(404) => "Open Library no tiene portada para este libro.",
            _ => FAIL,
        })?;
    let bytes = res
        .body_mut()
        .with_config()
        .limit(3_000_000)
        .read_to_vec()
        .map_err(|_| FAIL)?;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| FAIL)?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2400);
    limits.max_image_height = Some(2400);
    reader.limits(limits);
    let rgb = reader.decode().map_err(|_| FAIL)?.into_rgb8();
    if rgb.width() < 4 || rgb.height() < 4 {
        return Err(FAIL);
    }
    Ok(egui::ColorImage::from_rgb(
        [rgb.width() as usize, rgb.height() as usize],
        rgb.as_raw(),
    ))
}

pub fn label(k: &str) -> &str {
    match k {
        "Titulo" => "Título",
        "Subtitulo" => "Subtítulo",
        "LugarEdición" => "Lugar de edición",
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

fn line(ui: &mut egui::Ui, k: &str, v: &str) {
    if v.trim().is_empty() {
        return;
    }
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(145.);
            ui.add(
                egui::Label::new(egui::RichText::new(label(k)).color(view::TEAL).strong()).wrap(),
            );
        });
        ui.add(egui::Label::new(v).wrap().selectable(true));
    });
    ui.separator();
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
            ui.collapsing(format!("{} · {}", label(k), a.len()), |ui| {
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
    pub fn new(book: &Book) -> Self {
        Self {
            book: book.clone(),
            cover: Cover::Idle,
        }
    }
    fn image(&mut self, ui: &mut egui::Ui) {
        let Some(key) = image_key(&self.book) else {
            return;
        };
        if let Cover::Waiting(rx) = &self.cover {
            match rx.try_recv() {
                Ok(Ok(image)) => {
                    self.cover = Cover::Ready(ui.ctx().load_texture(
                        "portada",
                        image,
                        egui::TextureOptions::LINEAR,
                    ))
                }
                Ok(Err(message)) => self.cover = Cover::Failed(message),
                Err(TryRecvError::Disconnected) => {
                    self.cover = Cover::Failed("Se interrumpió la descarga.")
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        match &self.cover {
            Cover::Idle => {
                if ui.button("Ver portada en Open Library").clicked() {
                    let (tx, rx) = mpsc::channel();
                    let ctx = ui.ctx().clone();
                    std::thread::spawn(move || {
                        let _ = tx.send(download(&key));
                        ctx.request_repaint();
                    });
                    self.cover = Cover::Waiting(rx);
                }
            }
            Cover::Waiting(_) => {
                ui.spinner();
            }
            Cover::Failed(msg) => {
                ui.label(*msg);
            }
            Cover::Ready(texture) => {
                ui.vertical_centered(|ui| {
                    ui.add(egui::Image::new(texture).max_height(190.).corner_radius(5));
                    ui.hyperlink_to(
                        "Portada de Open Library",
                        format!("https://covers.openlibrary.org/b/{key}-L.jpg"),
                    );
                });
            }
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> bool {
        let mut open = true;
        let space = ctx.content_rect().size();
        let id = egui::Id::unique("book-details");
        let response = egui::Modal::new(id)
            .area(egui::Modal::default_area(id).fade_in(false))
            .frame(
                egui::Frame::new()
                    .fill(view::PAPER)
                    .inner_margin(18)
                    .corner_radius(12),
            )
            .show(ctx, |ui| {
                ui.set_width((space.x - 70.).min(590.));
                ui.horizontal(|ui| {
                    view::heading(ui, "Ficha del libro");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Cerrar").clicked() {
                            open = false;
                        }
                    });
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt((&self.book.title, &self.book.isbn, self.book.local_id))
                    .max_height(space.y - 135.)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&self.book.title).size(20.).strong(),
                            )
                            .wrap(),
                        );
                        ui.horizontal_wrapped(|ui| {
                            for source in &self.book.sources {
                                view::source_tag(ui, source);
                            }
                        });
                        self.image(ui);
                        let b = &self.book;
                        for (k, v) in [
                            ("Autor", &b.author),
                            ("Editorial", &b.publisher),
                            ("Año", &b.year),
                            ("ISBN-13", &b.isbn),
                        ] {
                            line(ui, k, v);
                        }
                        if let Some(map) = b.original.as_ref().and_then(|v| v.as_object()) {
                            ui.collapsing(
                                format!("Registro original · {} campos", map.len()),
                                |ui| {
                                    for (k, v) in map {
                                        nested(ui, k, v);
                                    }
                                },
                            );
                        }
                        for (k, v) in &b.fields {
                            if let Some(raw) = b.original.as_ref().and_then(|r| r.get(k))
                                && (raw.is_array() || raw.is_object())
                            {
                                nested(ui, k, raw);
                            } else {
                                line(ui, k, v);
                            }
                        }
                    });
            });
        open && !response.should_close()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Consulta la API de portadas"]
    fn live_cover() {
        let image = download("id/7382591").unwrap();
        assert!(image.resolution()[0] > 30);
    }
}
