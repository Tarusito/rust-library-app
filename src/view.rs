use crate::library::Book;
use eframe::egui::{self, Color32 as Color, Rect, RichText, Stroke, Ui, vec2};

pub const TEAL: Color = Color::from_rgb(15, 102, 90);
pub const PAPER: Color = Color::from_rgb(248, 248, 243);
pub const INK: Color = Color::from_rgb(30, 53, 49);
const MUTED: Color = Color::from_rgb(82, 104, 97);
const RULE: Color = Color::from_rgb(215, 225, 217);
const MINT: Color = Color::from_rgb(226, 240, 230);
const RED: Color = Color::from_rgb(196, 88, 61);
const GOLD: Color = Color::from_rgb(233, 175, 75);

pub fn header(ui: &mut Ui, total: usize, read: usize) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(38., 38.), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(r, 10, TEAL);
        for x in [9., 15., 21.] {
            let from = r.min + vec2(x, 10.);
            p.line_segment(
                [from, from + vec2(if x > 20. { 6. } else { 0. }, 18.)],
                Stroke::new(3., Color::WHITE),
            );
        }
        ui.label(RichText::new("Mi biblioteca").size(26.).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let count = if total == 1 {
                "1 libro".into()
            } else {
                format!("{total} libros")
            };
            let caption = if total == 0 {
                count
            } else {
                format!("{count}   ·   {read} leídos")
            };
            egui::Frame::new()
                .fill(MINT)
                .corner_radius(16)
                .inner_margin(egui::Margin::symmetric(12, 6))
                .show(ui, |ui| {
                    ui.label(RichText::new(caption).color(TEAL).strong());
                });
        });
    });
}

pub fn heading(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(18.).strong());
}

pub fn primary(ui: &mut Ui, label: &str, w: f32, h: f32) -> bool {
    ui.add_sized(
        [w, h],
        egui::Button::new(RichText::new(label).size(15.).color(Color::WHITE))
            .fill(TEAL)
            .corner_radius(7),
    )
    .clicked()
}

pub enum Icon {
    Camera,
    Photo,
    Plus,
}

pub fn secondary(ui: &mut Ui, text: &str, icon: Icon) -> egui::Response {
    let response = ui.add(
        egui::Button::new(
            RichText::new(format!("       {text}  "))
                .size(14.)
                .color(TEAL),
        )
        .min_size(vec2(0., 32.))
        .fill(Color::WHITE)
        .stroke(Stroke::new(1., RULE))
        .corner_radius(7),
    );
    let p = ui.painter();
    let at = response.rect.left_center() + vec2(16., 0.);
    let s = Stroke::new(1.5, TEAL);
    let frame = |w, h| {
        p.rect_stroke(
            Rect::from_center_size(at, vec2(w, h)),
            2,
            s,
            egui::StrokeKind::Middle,
        )
    };
    match icon {
        Icon::Camera => {
            frame(16., 11.);
            p.circle_stroke(at, 3., s);
            p.line_segment([at + vec2(-3., -7.), at + vec2(3., -7.)], s);
        }
        Icon::Photo => {
            frame(15., 14.);
            p.circle_filled(at + vec2(-3., -3.), 1.4, TEAL);
            p.line_segment([at + vec2(-6., 5.), at + vec2(2., -2.)], s);
            p.line_segment([at + vec2(2., -2.), at + vec2(7., 3.)], s);
        }
        Icon::Plus => {
            for d in [vec2(0., 6.), vec2(6., 0.)] {
                p.line_segment([at - d, at + d], s);
            }
        }
    }
    response
}

pub fn source_tag(ui: &mut Ui, name: &str) {
    let (bg, fg) = match name {
        "Open Library" => (Color::from_rgb(227, 235, 252), Color::from_rgb(44, 78, 143)),
        "BNE" => (MINT, TEAL),
        _ => (Color::from_rgb(244, 239, 221), Color::from_rgb(107, 76, 33)),
    };
    egui::Frame::new()
        .fill(bg)
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(7, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(name).color(fg).size(12.).strong());
        });
}
pub fn book_row(ui: &mut Ui, book: &Book, actions: impl FnOnce(&mut Ui)) -> bool {
    let mut details = false;
    egui::Frame::new()
        .fill(Color::WHITE)
        .stroke(Stroke::new(1., RULE))
        .inner_margin(12)
        .corner_radius(10)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(34., 46.), egui::Sense::hover());
                let p = ui.painter();
                let color = [TEAL, RED, GOLD, MUTED][book.title.len() % 4];
                p.rect_filled(r, 4, color);
                p.vline(
                    r.left() + 6.,
                    r.y_range(),
                    Stroke::new(1., Color::from_white_alpha(120)),
                );
                for (dy, len) in [(12., 16.), (16., 11.)] {
                    let a = r.min + vec2(11., dy);
                    p.line_segment([a, a + vec2(len, 0.)], Stroke::new(1.5, Color::WHITE));
                }
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - 150.).max(110.));
                    ui.spacing_mut().item_spacing.y = 4.;
                    ui.add(egui::Label::new(RichText::new(&book.title).size(17.).strong()).wrap());
                    let detail = [book.author.as_str(), &book.publisher, &book.year]
                        .into_iter()
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join("   ·   ");
                    if !detail.is_empty() {
                        ui.add(egui::Label::new(RichText::new(detail).color(MUTED)).wrap());
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.;
                        for source in &book.sources {
                            source_tag(ui, source);
                        }
                        details = ui.link("Ver ficha").clicked();
                    });
                    if let Some(id) = book.local_id {
                        ui.label(RichText::new(format!("Ejemplar · {id}")).color(MUTED));
                    }
                    if !book.isbn.is_empty() {
                        ui.label(RichText::new(format!("ISBN {}", book.isbn)).color(MUTED));
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), actions);
            });
        });
    details
}

pub fn illustration(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(16.);
        let (r, _) = ui.allocate_exact_size(vec2(160., 90.), egui::Sense::hover());
        let p = ui.painter();
        let base = r.center_bottom() - vec2(0., 10.);
        let cream = Color::from_rgb(255, 244, 218);
        p.circle_filled(base - vec2(0., 28.), 49., MINT);
        for (x, w, h, c) in [
            (-55., 15., 53., RED),
            (-39., 11., 43., GOLD),
            (-27., 18., 64., TEAL),
        ] {
            let top = base + vec2(x, -h);
            p.rect_filled(Rect::from_min_size(top, vec2(w, h)), 2, c);
            for y in [6., h - 8.] {
                p.line_segment(
                    [top + vec2(3., y), top + vec2(w - 3., y)],
                    Stroke::new(1.5, cream),
                );
            }
        }
        for (i, c) in [INK, RED, GOLD].into_iter().enumerate() {
            let a = base + vec2(-3. + (i % 2) as f32 * 6., -12. * (i + 1) as f32);
            p.rect_filled(Rect::from_min_size(a, vec2(53., 12.)), 3, c);
            p.rect_filled(
                Rect::from_min_size(a + vec2(4., 2.), vec2(49., 8.)),
                1,
                cream,
            );
        }
        p.line_segment(
            [base - vec2(74., 0.), base + vec2(74., 0.)],
            Stroke::new(3., INK),
        );
        ui.add_space(8.);
        heading(ui, title);
        ui.label(RichText::new(subtitle).color(MUTED).size(14.));
    });
}
