//! A spacing the person sets: typed in a box, slid, or picked. Snap, the grid and Multi-wire all ask for theirs here.
//!
//! The value is in the project's length unit, and so are the numbers shown; the steps and the picks are chosen in
//! millimetres. Any distance above 0 can be typed; the slider goes from step to step.

use ecad_canvas::session::parse_distance;
use ecad_model::LengthUnit;
use ecad_model::document::sheet::unit_scale;
use ecad_model::geometry::units::decimal_text;
use ecad_text_macros::tr;
use ecad_widgets::control::{TextEntry, slider};
use ecad_widgets::prim;
use eframe::egui;

/// The widths of the box and of the slider.
const BOX_W: f32 = 76.0;
const SLIDER_W: f32 = 84.0;

/// What is offered besides typing, in millimetres.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Offered {
    /// The slider's first place, and its step.
    pub step: f64,
    /// Its last place.
    pub most: f64,
    pub picks: &'static [f64],
}

/// A spacing and what it is asked with.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Spacing {
    /// The stable id of its box; the slider's is the same with `.slider`.
    pub id: &'static str,
    pub now: f64,
    pub unit: LengthUnit,
    pub offered: Offered,
}

/// What the person did this frame.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Answer {
    pub to: Option<f64>,
    /// The box has the keyboard, or the slider is held.
    pub held: bool,
}

/// `v` as it is shown, without its unit. Four decimals of an inch: 2.5 mm is 0.0984 in.
pub(crate) fn words(v: f64, unit: LengthUnit) -> String {
    decimal_text(v, if unit == LengthUnit::Inch { 4 } else { 3 })
}

impl Spacing {
    /// Each pick, and its words.
    fn picks(&self) -> Vec<(f64, String)> {
        self.offered.picks.iter().map(|mm| mm * unit_scale(self.unit)).map(|v| (v, words(v, self.unit))).collect()
    }

    /// The width it takes in a row with `gap` between its controls.
    pub(crate) fn width(&self, ui: &egui::Ui, gap: f32) -> f32 {
        BOX_W + gap + SLIDER_W + self.picks().iter().map(|(_, w)| gap + prim::Chip::new(w).width(ui)).sum::<f32>()
    }

    /// Its controls, in the row `ui` lays out.
    pub(crate) fn show(self, ui: &mut egui::Ui) -> Answer {
        let title = tr!("shell.toggles.spacing");
        let id = egui::Id::unique(self.id);
        let read = |t: &str| parse_distance(&t.replace(',', ".")).filter(|v| *v > 0.0);
        let mut to = None;
        // What is typed stays as typed while the box has the keyboard.
        let typed = if ui.memory(|m| m.has_focus(id)) { ui.data(|d| d.get_temp::<String>(id)) } else { None };
        let mut text = typed.unwrap_or_else(|| words(self.now, self.unit));
        let wrong = read(&text).is_none().then(|| tr!("shell.wire_set.a_distance"));
        // A scope: what follows the box starts after it, its unit included.
        let field = ui
            .scope(|ui| TextEntry::new(&mut text, title).id(id).author_id(self.id).hint(self.unit.sign()).invalid(wrong).width(BOX_W).show(ui))
            .inner;
        if field.changed() {
            to = read(&text);
        }
        ui.data_mut(|d| d.insert_temp(id, text));
        let scale = unit_scale(self.unit);
        let mut at = self.now;
        let rail = slider(ui, &mut at, (self.offered.step * scale, self.offered.most * scale), title, SLIDER_W);
        prim::author_id(&rail, &format!("{}.slider", self.id));
        if rail.changed() && (at - self.now).abs() > 1e-9 {
            to = Some(at);
        }
        for (v, words) in self.picks() {
            if prim::Chip::new(&words).selected((v - self.now).abs() < 1e-6).show(ui).response.clicked() {
                to = Some(v);
            }
        }
        Answer { to, held: field.has_focus() || rail.dragged() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spacing_reads_in_the_projects_unit() {
        let mm = LengthUnit::Millimetre;
        assert_eq!((words(2.5, mm), words(5.0, mm)), ("2.5".into(), "5".into()));
        assert_eq!(words(2.5 / 25.4, LengthUnit::Inch), "0.0984");
    }
}
