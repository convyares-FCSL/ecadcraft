//! **Scale…**: two values in the PLC, and what each is of the signal, for an analogue channel whose program has figures of its own.
//!
//! # Semantics
//! - It holds from the next connection on: a trial that is joined goes on with the one it has.
//! - It is kept on this computer, with the address of the PLC.

use ecad_engine::simulation::plc::scale::Scale;
use ecad_engine::simulation::things::Kept as Id;
use ecad_plc_link::value::ValueType;
use ecad_simulation::signals::Span;
use ecad_text_macros::tr;
use ecad_widgets::control::TextEntry;
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Kind, Tone};
use ecad_widgets::tokens::space;
use eframe::egui;

use crate::shell::app::App;
use crate::simulation::panel::read_number;
use crate::simulation::words::number;

const DIALOG: &str = "ecad.simulation.plc.scale";
const FIELD_W: f32 = 110.0;

/// The scale of a channel while it is typed.
pub(super) struct Scaling {
    id: Id,
    name: String,
    unit: String,
    /// In the PLC and of the signal, the low one first: as typed.
    raw: [String; 2],
    range: [String; 2],
}

impl Scaling {
    /// `None`: the channel has no signal to scale. `kind`: the type of its variable, where the PLC has it.
    pub(super) fn new(id: Id, name: String, span: Option<Span>, kind: Option<ValueType>, own: Option<Scale>) -> Option<Scaling> {
        let span = span?;
        let scale = own.unwrap_or_else(|| Scale::usual(kind.unwrap_or(ValueType::Int), &span));
        let unit = span.unit.as_ref().map(|unit| unit.label().to_string()).unwrap_or_default();
        Some(Scaling { id, name, unit, raw: scale.raw().map(number), range: scale.range().map(number) })
    }

    fn read(&self) -> Option<Scale> {
        let two = |of: &[String; 2]| Some([read_number(&of[0])?, read_number(&of[1])?]);
        Scale::new(two(&self.raw)?, two(&self.range)?).ok()
    }
}

impl App {
    pub(super) fn scale_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut scaling) = self.simulation.plc.scaling.take() else { return };
        let is_joined = self.simulation.plc.is_joined();
        let read = scaling.read();
        let title = tr!("simulation.plc.scale.title", name = scaling.name.clone());
        let shown = Dialog::new(egui::Id::unique(DIALOG), &title, DIALOG).small().show(
            ctx,
            |ui| {
                prim::body(ui, tr!("simulation.plc.scale.how"), true);
                ui.add_space(space::M);
                let unit = scaling.unit.clone();
                let ends = [tr!("simulation.plc.scale.low"), tr!("simulation.plc.scale.high")];
                for ((end, raw), of) in ends.into_iter().zip(&mut scaling.raw).zip(&mut scaling.range) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = space::M;
                        let words = tr!("simulation.plc.scale.in_plc", end = end.to_string());
                        TextEntry::new(raw, &words).number("").width(FIELD_W).show(ui);
                        prim::body(ui, tr!("simulation.plc.scale.in_the_plc_is"), true);
                        let words = tr!("simulation.plc.scale.of_signal", end = end.to_string());
                        TextEntry::new(of, &words).number(&unit).width(FIELD_W).show(ui);
                    });
                    ui.add_space(space::S);
                }
                if read.is_none() {
                    prim::note(ui, tr!("simulation.plc.scale.wrong"), Tone::Error);
                } else if is_joined {
                    prim::note(ui, tr!("simulation.plc.scale.next_time"), Tone::Neutral);
                }
            },
            |ui| {
                let why = read.is_none().then(|| tr!("simulation.plc.scale.wrong"));
                let done = action(ui, tr!("simulation.line.use"), Kind::Primary, "ecad.simulation.plc.scale.use", why).clicked();
                let usual = action(ui, tr!("simulation.plc.scale.usual"), Kind::Secondary, "ecad.simulation.plc.scale.usual", None).clicked();
                (done, usual)
            },
        );
        match (shown.footer, scaling.read()) {
            ((true, _), Some(scale)) => self.keep_plc(|kept| kept.set_scale(&scaling.id, Some(scale))),
            ((_, true), _) => self.keep_plc(|kept| kept.set_scale(&scaling.id, None)),
            ((_, false), _) if shown.closed => {}
            ((_, false), _) => self.simulation.plc.scaling = Some(scaling),
        }
    }
}
