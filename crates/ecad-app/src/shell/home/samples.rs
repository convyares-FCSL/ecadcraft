//! Home's Samples view: each sample with **Open**, to look round in it, and **Use**, which asks for the name and folder of
//! a project of one's own that starts from it ([`ecad_engine::samples`]).

use ecad_text_macros::tr;
use ecad_widgets::prim::{self, Kind, Tone};
use ecad_widgets::tokens::{line, size, space, ui_type};
use eframe::egui::{self, Rect, Sense, Stroke, pos2, vec2};

use super::{Do, LOOK_ROUND, USE_SAMPLE, list, words};
use crate::shell::app::App;

/// A sample's row and its picture.
const ROW_H: f32 = 76.0;
const SHEET: egui::Vec2 = vec2(85.0, 60.0);
/// The widest the list gets, so that a sample's buttons stay near its name.
const WIDEST: f32 = 960.0;

pub(super) fn view(t: &mut App, ui: &mut egui::Ui, todo: &mut Vec<Do>) {
    let s = ecad_widgets::SHELL;
    ui.set_max_width(ui.available_width().min(WIDEST));
    ui.spacing_mut().item_spacing.y = space::XS;
    ui.add_space(space::XL);
    words(ui, tr!("shell.home.samples"), ui_type::CAPTION, s.text_2);
    let samples = match t.samples() {
        Ok(all) => all,
        Err(e) => {
            prim::note(ui, &e.to_string(), Tone::Warning);
            return;
        }
    };
    if samples.is_empty() {
        words(ui, tr!("shell.home.no_samples"), ui_type::BODY, s.text_2);
        return;
    }
    words(ui, tr!("shell.home.samples_how"), ui_type::BODY, s.text_2);
    ui.add_space(space::S);
    let rule = Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line));
    ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), rule);
    ui.spacing_mut().item_spacing.y = 0.0;
    for sample in samples {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::hover());
        ui.painter().hline(rect.x_range(), rect.bottom(), rule);
        let sheet = Rect::from_min_size(rect.min + vec2(space::M, (ROW_H - SHEET.y) / 2.0), SHEET);
        list::picture(ui, sheet, None, false);
        let inner = Rect::from_min_max(pos2(sheet.right() + space::L, rect.top()), pos2(rect.right() - space::M, rect.bottom()));
        let across = egui::UiBuilder::new().id_salt(&sample.path).max_rect(inner).layout(egui::Layout::right_to_left(egui::Align::Center));
        ui.scope_builder(across, |ui| {
            ui.spacing_mut().item_spacing.x = space::M;
            let act = |ui: &mut egui::Ui, text: &str, how: &str, kind: Kind, id: &str| {
                let b = ui.add(prim::Button::new(text).kind(kind)).on_hover_text(how);
                prim::author_id(&b, &format!("{id}{}", sample.name));
                b.clicked()
            };
            if act(ui, tr!("shell.home.use_sample"), tr!("shell.home.use_sample_how"), Kind::Primary, USE_SAMPLE) {
                todo.push(Do::UseSample(sample.clone()));
            }
            if act(ui, tr!("shell.home.open_sample"), tr!("shell.home.open_sample_how"), Kind::Secondary, LOOK_ROUND) {
                todo.push(Do::LookRound(sample.clone()));
            }
            ui.add_space(space::L);
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = space::XXS;
                ui.add_space((ROW_H - ui_type::BODY.line - ui_type::SMALL.line - space::XXS).max(0.0) / 2.0);
                words(ui, &sample.name, ui_type::BODY_EMPHASIS, s.text);
                words(ui, &sample.about, ui_type::SMALL, s.text_2);
            });
        });
    }
    ui.add_space(size::CONTROL);
}
