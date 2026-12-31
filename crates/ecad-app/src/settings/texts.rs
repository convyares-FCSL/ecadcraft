//! The table of texts on Settings ▸ Text and tags: a row for each kind of text with whether it is shown, its height, bold, and
//! the text as it prints.
//!
//! # Semantics
//! - Whether a text is shown is its default (`text.<kind>.show`), set as the other lines set theirs. The height and the weight are
//!   its text style's, written by `textstyle` when they are left.
//! - Texts that print in the size of another (the Manufacturer, the location, the function and the fields of your own are as the
//!   Manufacturer Part No) show that size and have no box for it.
//! - A sample is the page's own drawing of the text, on its paper, with what is typed and not written yet. Its words are the
//!   project's where it has them. One is drawn where its row is in view, and again when something it is made from changed.
//!
//! Excluded: where a text stands; every symbol has its texts in the same places.

use ecad_engine::styles::draw::{TextSample, sample_picture};
use ecad_model::look::{ShownText, TextKind};
use ecad_model::objects::styles::text::Weight;
use ecad_model::registry::Entry;
use ecad_model::{Document, UserFieldNo, Word as _};
use ecad_text_macros::tr;
use ecad_widgets::control::TextEntry;
use ecad_widgets::prim::{self, Checkbox};
use ecad_widgets::table::{cells, read};
use ecad_widgets::tokens::{radius, size, ui_type};
use eframe::egui::{self, Rect, TextureHandle, pos2, vec2};

use crate::inspector::ticks;
use crate::settings::page::{Do, PageView};
use crate::settings::text_styles::label_of;
use crate::shell::app::App;

/// Points a millimetre of paper takes in a sample, and the free room over and under it in its row.
const PER_MM: f32 = 6.0;
const SAMPLE_PAD: f32 = 4.0;
/// From the line between two rows to the paper.
const PAPER_GAP: f32 = 4.0;
/// The height of a line of text with what hangs under it, as a share of its capitals.
const LINE: f32 = 1.6;
/// The table's pages.
const PAGES: &str = "ecad.settings.texts";
/// The columns: the name, whether it is shown, the height and bold. The sample has the rest, its paper as wide as the longest.
const COLUMNS: [f32; 4] = [220.0, 256.0, 84.0, 60.0];
const SHOWN_W: f32 = 240.0;
const HEIGHT_W: f32 = 60.0;
/// What says when the tags of strip terminals and of PLC channels are shown.
const TAG_STRIP: &str = "text.tag.show.strip";
const TAG_PLC: &str = "text.tag.show.plc";
/// The least a sample's paper is wide.
const SAMPLE_MIN_W: f32 = 80.0;
/// The widest a sample is drawn, in pixels.
const SAMPLE_MOST: u32 = 1600;

/// The words texts are shown with: those of a device of the project, and of the project itself.
#[derive(Debug, Clone, Default)]
pub(crate) struct Words {
    tag: Option<String>,
    description: Option<String>,
    manufacturer: Option<String>,
    part_no: Option<String>,
    location: Option<String>,
    function: Option<String>,
    title: Option<String>,
}

impl Words {
    /// Those of the first device with a tag, a description and a part, else of the first with a tag.
    fn read(doc: &Document) -> Words {
        let whole =
            |d: &&ecad_model::Device| d.tag().is_some() && d.description.is_some() && d.main.as_ref().is_some_and(|m| m.manufacturer.is_some());
        let device = doc.devices().values().find(whole).or_else(|| doc.devices().values().find(|d| d.tag().is_some()));
        let part = device.and_then(|d| d.main.as_deref());
        let project = doc.project();
        Words {
            tag: device.and_then(|d| d.tag_shown()),
            description: device.and_then(|d| d.description.as_ref()).map(ToString::to_string),
            manufacturer: part.and_then(|m| m.manufacturer.as_ref()).map(ToString::to_string),
            part_no: part.and_then(|m| m.manufacturer_part_no.as_ref()).map(ToString::to_string),
            location: project.locations.first().and_then(|l| project.location_designation(l.id)),
            function: project.functions.first().and_then(|f| project.function_designation(f.id)),
            title: project.info.title.as_ref().map(ToString::to_string),
        }
    }

    /// What `row` is shown with; its own name where neither the project nor the text gives words.
    fn of(&self, row: &Row) -> String {
        match row.show.map(|e| e.key) {
            Some(TAG_STRIP) => return "-X1".to_string(),
            Some(TAG_PLC) => return "-A1".to_string(),
            _ => {}
        }
        let project = match (row.text, row.kind) {
            (Some(ShownText::Manufacturer), _) => &self.manufacturer,
            (Some(ShownText::DeviceLocation), _) | (_, TextKind::LocationLabel) => &self.location,
            (Some(ShownText::Function), _) => &self.function,
            (Some(ShownText::ManufacturerPartNo), _) => &self.part_no,
            (_, TextKind::Tag | TextKind::PanelTag) => &self.tag,
            (_, TextKind::Description) => &self.description,
            (_, TextKind::TitleMain | TextKind::TitleValue | TextKind::Cover) => &self.title,
            _ => &None,
        };
        if let Some(words) = project {
            return words.clone();
        }
        let sign = match row.kind {
            TextKind::Tag | TextKind::PanelTag => "-K1",
            TextKind::PointLabel => "13",
            TextKind::Reference => "4/B3",
            TextKind::ContinuationName => "24V",
            TextKind::WireLabel => "101",
            TextKind::CableText => "-W1",
            TextKind::Grid | TextKind::TitleRev => "A",
            TextKind::TitlePage | TextKind::TerminalText => "1",
            TextKind::Address => "I0.0",
            TextKind::ChannelNumber => "0",
            TextKind::CableLength => "12 m",
            _ => return row.name.clone(),
        };
        sign.to_string()
    }
}

/// A row of the table.
struct Row {
    name: String,
    kind: TextKind,
    /// The text beside a symbol it is, of those.
    text: Option<ShownText>,
    /// Whether it is shown; none: always.
    show: Option<&'static Entry>,
    /// Whether the height and the weight are its own.
    sized: bool,
}

/// The rows: the texts at a symbol in the order they stand there, with the project's `named` fields of devices, then every
/// other kind.
fn rows(named: &[(UserFieldNo, String)]) -> Vec<Row> {
    use ecad_drawing_style::text::{show_entry, shown_entry};
    let mut out = Vec::new();
    for text in ShownText::AT_SYMBOL {
        let name = match text.user_field() {
            Some(n) if !named.iter().any(|(x, _)| *x == n) => continue,
            Some(n) => ticks::user_name(named, n),
            None => ticks::name(text).to_string(),
        };
        let (kind, show) = (text.kind(), shown_entry(text));
        let sized = show_entry(kind).is_some_and(|e| e.key == show.key);
        out.push(Row { name, kind, text: Some(text), show: Some(show), sized });
        if text == ShownText::Tag {
            for (key, name) in [(TAG_STRIP, tr!("settings.texts.tag_strip")), (TAG_PLC, tr!("settings.texts.tag_plc"))] {
                out.push(Row { name: name.to_string(), kind, text: Some(text), show: ecad_drawing_style::REGISTRY.find(key), sized: false });
            }
        }
    }
    for kind in TextKind::ALL {
        if !out.iter().any(|r| r.sized && r.kind == kind) {
            out.push(Row { name: label_of(kind).to_string(), kind, text: None, show: show_entry(kind), sized: true });
        }
    }
    out
}

/// The height of a row whose text is `height` millimetres high.
fn row_height(height: Option<f64>) -> f32 {
    height.map_or(0.0, |h| h as f32 * PER_MM * LINE + 2.0 * PAPER_GAP).max(size::ROW_TABLE)
}

/// A sample as it was drawn: from what, at how many pixels a point, and the picture.
pub(crate) struct Sample {
    of: TextSample,
    seen: Option<(u64, u64)>,
    scale: f32,
    picture: Option<TextureHandle>,
}

impl std::fmt::Debug for Sample {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.of.fmt(f)
    }
}

impl PageView {
    /// The font, and the table under it.
    pub(super) fn texts(&mut self, t: &mut App, ui: &mut egui::Ui, todo: &mut Option<Do>) {
        if let Some(d) = t.dialogs.project_props.as_mut() {
            d.own(ui, crate::settings::lines::Own::TextTable, "");
        }
        let words = match self.kept.words.take().or_else(|| t.read_doc(Words::read)) {
            Some(w) => w,
            None => return,
        };
        let on = t.writable();
        let wide = ui.available_width();
        let widths: Vec<f32> = COLUMNS.into_iter().chain([(wide - COLUMNS.iter().sum::<f32>()).max(120.0)]).collect();
        let titles = [
            tr!("commands.actions.text"),
            tr!("settings.text_styles.shown"),
            tr!("settings.texts.height_mm"),
            tr!("settings.text_styles.bold"),
            tr!("settings.texts.as_it_prints"),
        ];
        ui.spacing_mut().item_spacing.y = 0.0;
        let (head, _) = ui.allocate_exact_size(vec2(wide, size::ROW_TABLE), egui::Sense::hover());
        read::head(ui, head, &widths, &titles);
        let rows = rows(&self.kept.user_fields);
        let Some(set) = t.dialogs.project_props.as_ref().and_then(|d| d.text.as_ref()) else { return };
        // The pages are of the heights that are written: a row stays on its page while its height is typed.
        let written = |row: &Row| set.rows.iter().find(|r| r.kind == row.kind).map_or("", |r| r.written_height());
        let heights: Vec<f32> = rows.iter().map(|r| row_height(ecad_electrical::fields::text_height(written(r)).ok())).collect();
        let (room, jump) = (self.room_for_table(ui, 0.0), rows.iter().position(|r| r.show.is_some_and(|e| self.goes_to(e.key))));
        let (paper_w, mut widest) = (self.sample_w, 0.0_f32);
        ecad_widgets::paging::uneven(ui, egui::Id::unique(PAGES), &heights, room, jump, |ui, i| {
            let Some(row) = rows.get(i) else { return };
            let set = t.dialogs.project_props.as_ref().and_then(|d| d.text.as_ref());
            let Some((font, style)) = set.and_then(|s| Some((s.font.trim(), s.rows.iter().find(|r| r.kind == row.kind)?))) else { return };
            let height = ecad_electrical::fields::text_height(&style.height).ok();
            let of = TextSample {
                kind: row.kind,
                words: words.of(row),
                height: height.unwrap_or(1.0),
                weight: if style.bold { Weight::Bold } else { Weight::Regular },
                font: font.to_string(),
            };
            let (rect, _) = ui.allocate_exact_size(vec2(wide, row_height(height)), egui::Sense::hover());
            let picture = height.filter(|_| ui.is_rect_visible(rect)).and_then(|_| self.sample(t, ui.ctx(), row, of));
            read::ground(ui, rect, false);
            let cell: Vec<Rect> = read::cells_of(rect, &widths).map(|c| c.shrink2(vec2(read::PAD.x, 0.0))).collect();
            let [name, shown, height, bold, print] = cell.as_slice() else { return };
            let s = ecad_widgets::SHELL;
            write(ui, *name, &row.name, s.text);
            match row.show {
                None => write(ui, *shown, tr!("simulation.stands.always"), s.text_3),
                Some(e) => {
                    if let Some(v) = self.value(t, e) {
                        let label = format!("{}: {}", row.name, tr!("settings.text_styles.shown"));
                        within(ui, *shown, e.key, |ui| self.control(ui, e, &v.text, &label, on, SHOWN_W, todo));
                    }
                }
            }
            let set = t.dialogs.project_props.as_mut().and_then(|d| d.text.as_mut());
            if let Some(style) = set.and_then(|s| s.rows.iter_mut().find(|r| r.kind == row.kind)) {
                let word = row.kind.word();
                if row.sized {
                    let id = format!("ecad.projectsettings.text.{word}.height");
                    let label = format!("{}: {}", row.name, tr!("settings.text_styles.height"));
                    within(ui, *height, &id, |ui| {
                        ui.add_enabled_ui(on, |ui| TextEntry::new(&mut style.height, &label).author_id(&id).width(HEIGHT_W).show(ui))
                    });
                    let id = format!("ecad.projectsettings.text.{word}.bold");
                    let label = format!("{}: {}", row.name, tr!("settings.text_styles.bold"));
                    let r = within(ui, *bold, &id, |ui| ui.add_enabled_ui(on, |ui| Checkbox::new(&mut style.bold, "").name(&label).show(ui)).inner);
                    prim::author_id(&r, &id);
                } else {
                    write(ui, *height, &style.height, s.text_3);
                }
            }
            // The papers keep off the lines between the rows, and are all as wide as the longest text of the page needs.
            let size = picture.as_ref().map_or(egui::Vec2::ZERO, |p| p.size_vec2() / ui.ctx().pixels_per_point());
            widest = widest.max((size.x + 2.0 * SAMPLE_PAD).min(print.width()));
            let right = print.left() + paper_w.max(SAMPLE_MIN_W).min(print.width());
            let paper = Rect::from_min_max(pos2(print.left(), rect.top() + PAPER_GAP), pos2(right, rect.bottom() - PAPER_GAP));
            ui.painter().rect_filled(paper, radius::FIELD, ecad_widgets::color(ecad_model::palette::sheet::PAPER.sheet));
            if let Some(p) = picture {
                let at = Rect::from_min_size(pos2(paper.left() + SAMPLE_PAD, paper.center().y - size.y / 2.0), size);
                let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                ui.painter().with_clip_rect(ui.clip_rect().intersect(paper)).image(p.id(), at, uv, ecad_widgets::style::NO_TINT);
            }
        });
        if (widest - paper_w).abs() > 0.5 {
            self.sample_w = widest;
            ui.ctx().request_repaint();
        }
        self.kept.words = Some(words);
        if let Some((_, why)) = self
            .error
            .as_ref()
            .filter(|(k, _)| crate::settings::lines::place(k).is_some_and(|l| l.own == Some(crate::settings::lines::Own::TextTable)))
        {
            prim::note(ui, why, prim::Tone::Error);
        }
    }

    /// The picture of `of` for `row`, drawn when it or the project changed.
    fn sample(&mut self, t: &mut App, ctx: &egui::Context, row: &Row, of: TextSample) -> Option<TextureHandle> {
        let scale = ctx.pixels_per_point();
        let seen = self.kept.seen;
        if let Some(s) = self.samples.get(&row.name)
            && s.of == of
            && s.seen == seen
            && s.scale == scale
        {
            return s.picture.clone();
        }
        let per_mm = f64::from(PER_MM * scale);
        let image = t.read_doc(|doc| sample_picture(doc, &of, &ecad_model::palette::sheet::PAPER, per_mm, SAMPLE_MOST).ok()).flatten();
        let picture = image.map(|i| {
            let image = egui::ColorImage::from_rgba_premultiplied([i.width as usize, i.height as usize], &i.rgba);
            ctx.load_texture(format!("settings.texts.{}", row.name), image, egui::TextureOptions::LINEAR)
        });
        self.samples.insert(row.name.clone(), Sample { of, seen, scale, picture: picture.clone() });
        picture
    }
}

/// `words` in a cell, on one line.
pub(super) fn write(ui: &egui::Ui, cell: Rect, words: &str, ink: ecad_model::palette::Color) {
    let ink = ecad_widgets::color(ink);
    let g = cells::fitted(ui, words, ui_type::BODY, ink, cell.width());
    ui.painter().galley(pos2(cell.left(), cell.center().y - g.size().y / 2.0), g, ink);
}

/// A control in the middle of a cell.
pub(super) fn within<R>(ui: &mut egui::Ui, cell: Rect, id: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let at = Rect::from_center_size(cell.center(), vec2(cell.width(), size::CONTROL));
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    // A child of its own: the row has its room already, and the next one starts under it.
    add(&mut ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(at).layout(layout)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every kind of text has one row that sets its height, a text whose place is fixed on the sheet is always shown, and of
    /// the fields of your own only those with a name have one.
    #[test]
    fn every_kind_has_one_row() {
        let all = rows(&[(UserFieldNo::Two, "Circuit".into())]);
        for kind in TextKind::ALL {
            assert_eq!(all.iter().filter(|r| r.sized && r.kind == kind).count(), 1, "{kind:?}");
        }
        for kind in [TextKind::Grid, TextKind::TitleValue, TextKind::Table] {
            assert!(all.iter().all(|r| r.kind != kind || r.show.is_none()), "{kind:?}");
        }
        for kind in [TextKind::Tag, TextKind::WireLabel] {
            assert!(all.iter().all(|r| r.kind != kind || r.show.is_some()), "{kind:?}");
        }
        let own: Vec<&str> = all.iter().filter(|r| r.text.is_some_and(|t| t.user_field().is_some())).map(|r| r.name.as_str()).collect();
        assert_eq!(own, ["Circuit"]);
    }
}
