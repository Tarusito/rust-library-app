// The system is described in DESIGN.md. These values match mobile/src/tokens.css.
use crate::library::Book;
use eframe::egui::{
    self, Color32 as Color, CornerRadius, FontFamily, FontId, Rect, RichText, Sense, Stroke,
    TextureHandle, Ui, epaint::text::LayoutJob, pos2, vec2,
};
use std::sync::Arc;

pub const PAPER: Color = Color::from_rgb(254, 253, 251);
pub const INK: Color = Color::from_rgb(13, 13, 13);
pub const MUTED: Color = Color::from_rgb(82, 82, 82);
pub const ALERT: Color = Color::from_rgb(190, 35, 35);
const PAPER_2: Color = Color::from_rgb(246, 245, 242);
const PAPER_3: Color = Color::from_rgb(236, 235, 231);
const INK_2: Color = Color::from_rgb(41, 41, 41);
const RULE: Color = Color::from_rgb(219, 219, 216);
// Edges of fields, buttons and checkboxes: 3.4:1 on paper.
const EDGE: Color = Color::from_rgb(138, 138, 135);
// Teal means read, and marks the focus. Nothing else uses it.
const ACCENT: Color = Color::from_rgb(0, 116, 109);
const READ: Color = Color::from_rgb(195, 243, 239);
const READ_INK: Color = Color::from_rgb(2, 45, 43);

const RADIUS: u8 = 10;
const BOLD: &str = "bold";
const DEMI: &str = "demi";

/// Uses fonts of the operating system and keeps the ones of egui as a fallback.
pub fn install(ctx: &egui::Context) {
    #[cfg(target_os = "macos")]
    let files = [
        ("text", "/System/Library/Fonts/Avenir Next.ttc", 7),
        (DEMI, "/System/Library/Fonts/Avenir Next.ttc", 2),
        (BOLD, "/System/Library/Fonts/Avenir Next.ttc", 0),
    ];
    #[cfg(not(target_os = "macos"))]
    let files = [
        ("text", "C:\\Windows\\Fonts\\segoeui.ttf", 0),
        (DEMI, "C:\\Windows\\Fonts\\seguisb.ttf", 0),
        (BOLD, "C:\\Windows\\Fonts\\segoeuib.ttf", 0),
    ];
    let mut fonts = egui::FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    for (name, path, index) in files {
        let mut list = fallback.clone();
        if let Ok(bytes) = std::fs::read(path) {
            let mut data = egui::FontData::from_owned(bytes);
            data.index = index;
            fonts.font_data.insert(name.into(), Arc::new(data));
            list.insert(0, name.into());
        }
        let family = if name == "text" {
            FontFamily::Proportional
        } else {
            FontFamily::Name(name.into())
        };
        fonts.families.insert(family, list);
    }
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Light);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = vec2(12., 8.);
        style.spacing.button_padding = vec2(14., 7.);
        style.spacing.interact_size.y = 34.;
        style.spacing.window_margin = 18.into();
        style.spacing.menu_margin = 10.into();
        style.spacing.icon_width = 18.;
        style.spacing.icon_width_inner = 10.;
        for (text, size) in [
            (egui::TextStyle::Body, 15.),
            (egui::TextStyle::Button, 14.5),
            (egui::TextStyle::Small, 13.),
        ] {
            style.text_styles.insert(text, FontId::proportional(size));
        }
        style
            .text_styles
            .insert(egui::TextStyle::Heading, bold(20.));
        let v = &mut style.visuals;
        v.panel_fill = PAPER;
        v.window_fill = PAPER;
        v.window_corner_radius = 12.into();
        v.window_stroke = Stroke::new(1., EDGE);
        v.menu_corner_radius = 12.into();
        v.extreme_bg_color = PAPER;
        v.hyperlink_color = INK;
        v.selection.bg_fill = READ;
        v.selection.stroke = Stroke::new(2., ACCENT);
        let w = &mut v.widgets;
        w.noninteractive.fg_stroke.color = INK_2;
        w.noninteractive.bg_stroke = Stroke::new(1., RULE);
        for (state, fill, stroke) in [
            (&mut w.inactive, PAPER_2, EDGE),
            (&mut w.hovered, PAPER_3, MUTED),
            (&mut w.active, PAPER_3, INK),
            (&mut w.open, PAPER_3, INK),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::new(1., stroke);
            state.fg_stroke = Stroke::new(1.5, INK);
            state.corner_radius = CornerRadius::same(RADIUS);
            state.expansion = 0.;
        }
    });
}

fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BOLD.into()))
}

fn demi(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(DEMI.into()))
}

pub fn strong(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(demi(size)).color(INK)
}

/// Heads are bold and slightly tight.
pub fn head(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text)
        .font(bold(size))
        .color(INK)
        .extra_letter_spacing(size * -0.02)
}

pub fn heading(ui: &mut Ui, text: &str) {
    ui.label(head(text, 24.));
}

pub fn note(text: impl Into<String>) -> RichText {
    RichText::new(text).size(13.).color(MUTED)
}

/// The line that a group stands under. Hairlines go between its rows.
pub fn ink_rule(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.), Sense::hover());
    ui.painter().rect_filled(r, 0, INK);
}

pub fn hairline(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.), Sense::hover());
    ui.painter().rect_filled(r, 0, RULE);
}

pub fn tab(ui: &mut Ui, label: &str, active: bool) -> bool {
    let color = if active { INK } else { MUTED };
    let text = ui
        .painter()
        .layout_no_wrap(label.to_owned(), demi(15.), color);
    let (r, response) =
        ui.allocate_exact_size(vec2(text.size().x + 4., BAR_HEIGHT), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::accesskit::Role::Tab, true, active, label)
    });
    let color = if response.hovered() { INK } else { color };
    ui.painter().galley_with_override_text_color(
        pos2(r.left() + 2., r.center().y - text.size().y / 2.),
        text,
        color,
    );
    if active {
        let bar = Rect::from_min_max(pos2(r.left(), r.bottom() - 3.), r.max);
        ui.painter().rect_filled(bar, 0, INK);
    }
    focus_ring(ui, &response, r.shrink2(vec2(-6., 12.)), 6);
    response.clicked()
}
pub const BAR_HEIGHT: f32 = 60.;

fn focus_ring(ui: &Ui, response: &egui::Response, r: Rect, radius: u8) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            r,
            radius,
            Stroke::new(2., ACCENT),
            egui::StrokeKind::Outside,
        );
    }
}

/// 3849 is written 3.849.
fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

pub fn shelf_head(ui: &mut Ui, total: usize, read: usize) {
    ui.horizontal(|ui| {
        ui.label(head("Mis libros", 32.));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 20.;
            for (n, one, many) in [(read, "leído", "leídos"), (total, "libro", "libros")] {
                let p = ui.painter().clone();
                let figure = p.layout_no_wrap(thousands(n), bold(32.), INK);
                let word = if n == 1 { one } else { many };
                let word = p.layout_no_wrap(word.into(), FontId::proportional(15.), MUTED);
                let width = figure.size().x + 6. + word.size().x;
                let (r, _) = ui.allocate_exact_size(vec2(width, figure.size().y), Sense::hover());
                // Both runs stand on the same baseline.
                let baseline = |g: &egui::Galley| {
                    let row = &g.rows[0];
                    row.pos.y + row.glyphs.first().map_or(0., |glyph| glyph.pos.y)
                };
                let drop = baseline(&figure) - baseline(&word);
                let at = r.min + vec2(figure.size().x + 6., drop);
                p.galley(r.min, figure, INK);
                p.galley(at, word, MUTED);
            }
        });
    });
}

pub fn primary(ui: &mut Ui, label: &str, w: f32, h: f32) -> bool {
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        widgets.hovered.weak_bg_fill = INK_2;
        widgets.active.weak_bg_fill = MUTED;
        widgets.inactive.weak_bg_fill = INK;
        for state in [
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
        ] {
            state.bg_stroke = Stroke::new(1., INK);
        }
        ui.add_sized(
            [w, h],
            egui::Button::new(strong(label, 14.5).color(PAPER)).corner_radius(RADIUS),
        )
        .clicked()
    })
    .inner
}

pub enum Icon {
    Camera,
    Photo,
    Plus,
}

pub fn secondary(ui: &mut Ui, text: &str, icon: Icon) -> egui::Response {
    let response =
        ui.add(egui::Button::new(strong(format!("      {text}"), 14.5)).min_size(vec2(0., 38.)));
    let p = ui.painter();
    let at = response.rect.left_center() + vec2(22., 0.);
    let s = Stroke::new(1.5, INK);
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
            p.circle_filled(at + vec2(-3., -3.), 1.4, INK);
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
    let text = ui
        .painter()
        .layout_no_wrap(name.to_owned(), FontId::proportional(13.), MUTED);
    let (r, response) = ui.allocate_exact_size(text.size() + vec2(20., 6.), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, name));
    let edge = Stroke::new(1., RULE);
    ui.painter()
        .rect_stroke(r, 14, edge, egui::StrokeKind::Inside);
    ui.painter().galley(r.min + vec2(10., 3.), text, MUTED);
}

/// The reading state and its control: a box to tick that turns into a teal tag.
pub fn read_toggle(ui: &mut Ui, read: &mut bool) -> bool {
    let text = ui.painter().layout_no_wrap(
        "Leído".into(),
        demi(13.5),
        if *read { READ_INK } else { INK_2 },
    );
    let (r, response) = ui.allocate_exact_size(vec2(text.size().x + 38., 28.), Sense::click());
    if response.clicked() {
        *read = !*read;
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::accesskit::Role::CheckBox, true, *read, "Leído")
    });
    let p = ui.painter();
    let hover = response.hovered();
    if *read {
        p.rect_filled(r, 14, READ);
    } else {
        let edge = if hover { INK } else { RULE };
        p.rect_stroke(r, 14, Stroke::new(1., edge), egui::StrokeKind::Inside);
    }
    let mark = pos2(r.left() + 16., r.center().y);
    if *read {
        p.line(
            vec![
                mark + vec2(-5., 0.),
                mark + vec2(-1.5, 3.5),
                mark + vec2(5., -4.),
            ],
            Stroke::new(2., READ_INK),
        );
    } else {
        p.rect_stroke(
            Rect::from_center_size(mark, vec2(12., 12.)),
            3,
            Stroke::new(1.5, MUTED),
            egui::StrokeKind::Inside,
        );
    }
    p.galley(
        pos2(r.left() + 27., r.center().y - text.size().y / 2.),
        text,
        INK,
    );
    focus_ring(ui, &response, r, 14);
    response.clicked()
}

fn lines(
    ui: &Ui,
    text: &str,
    font: FontId,
    color: Color,
    width: f32,
    rows: usize,
) -> Arc<egui::Galley> {
    let mut job = LayoutJob::simple(text.to_owned(), font, color, width);
    job.wrap.max_rows = rows;
    ui.painter().layout_job(job)
}

/// Stands a cover, or a plain binding with its title, on the bottom edge of `space`.
pub fn cover(ui: &Ui, space: Rect, book: &Book, texture: Option<&TextureHandle>) {
    if let Some(texture) = texture {
        let size = texture.resolution_vec2();
        let scale = (space.width() / size.x).min(space.height() / size.y);
        let size = size * scale;
        let r = Rect::from_min_size(pos2(space.left(), space.bottom() - size.y), size);
        egui::Image::new(texture).paint_at(ui, r);
        ui.painter()
            .rect_stroke(r, 0, Stroke::new(1., RULE), egui::StrokeKind::Inside);
        return;
    }
    // The same title always gets the same tone and height.
    let hash = book
        .title
        .bytes()
        .fold(7usize, |h, b| (h * 31 + usize::from(b)) % 9973);
    let height = space.height() * [1., 0.94, 0.9, 1.][hash % 4];
    let r = Rect::from_min_max(pos2(space.left(), space.bottom() - height), space.max);
    let (fill, edge, text) = match hash % 5 {
        0 => (INK, INK, PAPER),
        1 => (PAPER_3, RULE, INK),
        2 => (PAPER_2, RULE, INK),
        3 => (PAPER, INK, INK),
        _ => (RULE, RULE, INK),
    };
    let corners = CornerRadius {
        nw: 2,
        ne: 2,
        sw: 0,
        se: 0,
    };
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    p.rect(
        r,
        corners,
        fill,
        Stroke::new(1., edge),
        egui::StrokeKind::Inside,
    );
    let small = r.width() < 80.;
    let hinge = if small { 5. } else { 8. };
    p.vline(
        r.left() + hinge,
        r.y_range(),
        Stroke::new(1., text.gamma_multiply(0.35)),
    );
    if small {
        return;
    }
    let size = (r.width() / 9.).clamp(14., 22.);
    let title = lines(
        ui,
        &book.title,
        bold(size),
        text,
        r.width() - hinge - 20.,
        ((r.height() - 24.) / (size * 1.37)) as usize,
    );
    p.galley(r.min + vec2(hinge + 10., 12.), title, text);
}

const CELL_WIDTH: f32 = 164.;
const CELL_PADDING: f32 = 20.;
const CAPTION_HEIGHT: f32 = 146.;

/// The measures of a shelf that fits in `width`.
pub struct Shelf {
    pub columns: usize,
    pub cell: egui::Vec2,
}

impl Shelf {
    pub fn new(width: f32) -> Self {
        let columns = ((width / CELL_WIDTH) as usize).max(1);
        let cell = width / columns as f32;
        let stand = (cell - CELL_PADDING) * 1.42;
        Self {
            columns,
            cell: vec2(cell, stand + CAPTION_HEIGHT),
        }
    }
}

/// One book standing on the shelf. Returns whether its record was requested.
pub fn on_shelf(
    ui: &mut Ui,
    r: Rect,
    id: egui::Id,
    book: &Book,
    texture: Option<&TextureHandle>,
    read: &mut bool,
) -> bool {
    let width = r.width() - CELL_PADDING;
    let base = r.bottom() - CAPTION_HEIGHT;
    let stand = Rect::from_min_max(r.min, pos2(r.left() + width, base));
    let hit = Rect::from_min_max(r.min, pos2(r.left() + width, base + 76.));
    let response = ui
        .interact(hit, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::accesskit::Role::Button,
            true,
            format!("Ver ficha de {}", book.title),
        )
    });
    cover(ui, stand, book, texture);
    // Neighbours share the edge of their cells, so the rule runs unbroken along the row.
    let rule = if response.hovered() { 3. } else { 1. };
    ui.painter().rect_filled(
        Rect::from_min_size(pos2(r.left(), base), vec2(r.width(), rule)),
        0,
        INK,
    );
    focus_ring(ui, &response, hit, 4);
    let mut y = base + 10.;
    let mut text = |text: &str, font, color, rows| {
        if !text.is_empty() {
            let galley = lines(ui, text, font, color, width, rows);
            let height = galley.size().y;
            ui.painter().galley(pos2(r.left(), y), galley, color);
            y += height + 1.;
        }
    };
    // A binding already carries the title.
    if texture.is_some() {
        text(&book.title, demi(14.5), INK, 2);
    }
    let by = if book.author.is_empty() {
        &book.publisher
    } else {
        &book.author
    };
    let rows = if texture.is_some() { 1 } else { 2 };
    text(
        &by.replace(" · ", "; "),
        FontId::proportional(13.5),
        INK_2,
        rows,
    );
    let foot = Rect::from_min_size(pos2(r.left(), base + 80.), vec2(width, 28.));
    ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt(id)
            .max_rect(foot)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            read_toggle(ui, read);
            // Copies of the same title are told apart by their number.
            if let Some(copy) = book.local_id {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(note(format!("n.º {copy}"))).truncate());
                });
            }
        },
    );
    response.on_hover_text(&book.title).clicked()
}

/// One catalogue result. Returns whether its record was requested.
pub fn book_row(
    ui: &mut Ui,
    book: &Book,
    texture: Option<&TextureHandle>,
    actions: impl FnOnce(&mut Ui),
) -> bool {
    let mut details = false;
    ui.add_space(6.);
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(66., 98.), Sense::hover());
        cover(ui, r, book, texture);
        ui.add_space(8.);
        ui.vertical(|ui| {
            ui.set_width((ui.available_width() - 150.).max(110.));
            ui.spacing_mut().item_spacing.y = 4.;
            ui.add(egui::Label::new(strong(&book.title, 17.)).wrap());
            let author = book.author.replace(" · ", "; ");
            if !author.is_empty() {
                ui.add(egui::Label::new(author).wrap());
            }
            let edition = [book.publisher.as_str(), &book.year]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
            if !edition.is_empty() {
                ui.add(egui::Label::new(note(edition)).wrap());
            }
            if !book.isbn.is_empty() {
                ui.label(note(format!("ISBN {}", book.isbn)));
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.;
                for source in &book.sources {
                    source_tag(ui, source);
                }
                details = ui.link(strong("Ver ficha", 14.5).underline()).clicked();
            });
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), actions);
    });
    ui.add_space(6.);
    hairline(ui);
    details
}

/// What belongs here and how to fill it, on an empty shelf.
pub fn empty(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.add_space(72.);
    ui.add(egui::Label::new(head(title, 32.)).wrap());
    ink_rule(ui);
    ui.add_space(4.);
    ui.add(egui::Label::new(RichText::new(subtitle).color(MUTED)).wrap());
}
