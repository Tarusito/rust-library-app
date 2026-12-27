#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod library;

use eframe::egui::{self, Color32, RichText};
use library::Library;

const TEAL: Color32 = Color32::from_rgb(15, 105, 94);

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([580.0, 480.0])
            .with_min_inner_size([360.0, 320.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Mi biblioteca",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_theme(egui::Theme::Light);
            let library = cc
                .storage
                .and_then(|storage| eframe::get_value(storage, eframe::APP_KEY))
                .unwrap_or_default();
            Ok(Box::new(Bookshelf {
                library,
                ..Default::default()
            }))
        }),
    )
}

#[derive(Default)]
struct Bookshelf {
    library: Library,
    title: String,
    error: Option<&'static str>,
}

impl eframe::App for Bookshelf {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, eframe::APP_KEY, &self.library);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let paper = Color32::from_rgb(248, 248, 243);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(paper).inner_margin(24))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(10.0, 10.0);
                ui.label(RichText::new("Mi biblioteca").size(30.0).strong());
                let total = self.library.books.len();
                let read = self.library.read_count();
                if total > 0 {
                    ui.label(format!("Leídos  {read} de {total}"));
                    ui.add(
                        egui::ProgressBar::new(read as f32 / total as f32)
                            .fill(TEAL)
                            .desired_height(5.0),
                    );
                }
                ui.add_space(6.0);
                self.add_form(ui);
                ui.add_space(6.0);
                if self.library.books.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(54.0);
                        ui.label(RichText::new("Tu lista está vacía").size(19.0).strong());
                        ui.label("Añade el primer libro que quieras leer.");
                    });
                } else {
                    self.book_list(ui);
                }
            });
    }
}

impl Bookshelf {
    fn add_form(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let field = ui.add_sized(
                [ui.available_width() - 98.0, 36.0],
                egui::TextEdit::singleline(&mut self.title)
                    .hint_text("Título del libro")
                    .font(egui::FontId::proportional(16.0))
                    .margin(8),
            );
            if field.changed() {
                self.error = None;
            }
            let enter = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            let button =
                egui::Button::new(RichText::new("Añadir").size(15.0).color(Color32::WHITE))
                    .fill(TEAL)
                    .corner_radius(6);
            if ui.add_sized([88.0, 36.0], button).clicked() || enter {
                self.error = self.library.add(&self.title).err();
                if self.error.is_none() {
                    self.title.clear();
                }
                field.request_focus();
            }
        });
        if let Some(message) = self.error {
            ui.colored_label(Color32::from_rgb(164, 54, 35), message);
        }
    }

    fn book_list(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            let mut remove = None;
            for (index, book) in self.library.books.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    let title = RichText::new(&book.title).size(16.0);
                    let title = if book.read {
                        title.strikethrough().weak()
                    } else {
                        title
                    };
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width() - 78.0, 30.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.checkbox(&mut book.read, title);
                        },
                    );
                    if ui.button("Quitar").clicked() {
                        remove = Some(index);
                    }
                });
                ui.separator();
            }
            if let Some(index) = remove {
                self.library.books.remove(index);
                self.error = None;
            }
        });
    }
}
