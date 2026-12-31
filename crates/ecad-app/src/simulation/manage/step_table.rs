//! How devices stand at the start, in a table: the device, what is done to it, and the value, each in a cell of its own that can be typed over.
//!
//! # Semantics
//! - What fits a thing comes from the engine ([`ecad_engine::simulation::drawn::Drawn::steps_for`]); nothing is offered beside that. A circuit
//!   begins at once, so what takes time is not.
//! - A value is typed as it is shown. What does not read is refused under its cell, and the row stays.

use std::sync::Arc;

use ecad_simulation::names::PositionNames;
use ecad_simulation::script::{Action, Step};
use ecad_text_macros::{en, tr};
use ecad_widgets::pick::{PickItem, PickList, PickSelect, Picked};
use ecad_widgets::prim::{self, Button, Tone};
use ecad_widgets::table::{Cell, Column, ColumnId, Holds, Table, TableEvent, TableSource, Width};
use ecad_widgets::tokens::{size, space};
use eframe::egui::{self, vec2};

use super::{Reading, plain_table, renew};
use crate::simulation::panel::read_number;
use crate::simulation::sentence::{short, verb};

const THING: ColumnId = ColumnId(0);
const DO: ColumnId = ColumnId(1);
const VALUE: ColumnId = ColumnId(2);
const WRONG: ColumnId = ColumnId(3);
/// The width of the field a thing is picked in.
const PICK_W: f32 = 280.0;

/// The rows.
struct Rows {
    cols: Vec<Column>,
    keys: Vec<usize>,
    steps: Vec<Step>,
    /// What is wrong with each.
    wrong: Vec<Option<String>>,
    reading: Option<Arc<Reading>>,
}

/// The table between frames.
pub(super) struct StepTable {
    rows: Rows,
    table: Table<usize>,
    /// The thing picked to add a row for, by its name.
    picked: Option<String>,
}

impl StepTable {
    pub(super) fn new(salt: &'static str) -> StepTable {
        let cols = vec![
            Column::pick(THING.0, en!("commands.actions.device"), Width::Initial(150.0)).unsorted().holds(Holds::Item),
            Column::pick(DO.0, en!("simulation.settings.starts"), Width::Initial(130.0)).unsorted(),
            Column::set(VALUE.0, en!("settings.sheets.value"), Width::Initial(90.0)).unsorted(),
            Column::read(WRONG.0, "", Width::Remainder).unsorted(),
        ];
        let rows = Rows { cols, keys: Vec::new(), steps: Vec::new(), wrong: Vec::new(), reading: None };
        StepTable { rows, table: plain_table(salt, "start", en!("simulation.settings.start_empty")), picked: None }
    }

    /// Has it show `steps`, and what is `wrong` with each.
    pub(super) fn set(&mut self, steps: &[Step], wrong: Vec<Option<String>>, reading: &Arc<Reading>) {
        let r = &mut self.rows;
        (r.steps, r.wrong, r.keys, r.reading) = (steps.to_vec(), wrong, (0..steps.len()).collect(), Some(reading.clone()));
        renew(&mut self.table, &self.rows);
    }

    /// Draws it. The steps, once they were changed.
    pub(super) fn show(&mut self, ui: &mut egui::Ui) -> Option<Vec<Step>> {
        let mut out = None;
        for event in super::low_table(ui, &mut self.table, &self.rows) {
            match event {
                TableEvent::Commit { key, col, value } => match self.rows.with(key, col, &value) {
                    Some(step) => {
                        let mut steps = self.rows.steps.clone();
                        if let Some(at) = steps.get_mut(key) {
                            *at = step;
                        }
                        out = Some(steps);
                    }
                    None => self.table.refuse(key, col, tr!("simulation.settings.no_number")),
                },
                TableEvent::Selected(_) | TableEvent::GoTo { .. } | TableEvent::Open(_) | TableEvent::Button { .. } => {}
                TableEvent::Export(what) => crate::workspace::export(ui, what),
            }
        }
        out
    }

    /// The buttons under it: what takes off the rows that are picked, and what adds one. The steps, once changed.
    pub(super) fn tools(&mut self, ui: &mut egui::Ui) -> Option<Vec<Step>> {
        let mut out = None;
        let picked: Vec<usize> = self.table.selection.keys().iter().copied().filter(|k| *k < self.rows.steps.len()).collect();
        let reading = self.rows.reading.clone()?;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(space::S, space::S);
            ui.set_min_height(size::CONTROL);
            let off = Button::new(tr!("panels.update_3d.take_off")).small();
            if ui.add(if picked.is_empty() { off.disabled(tr!("simulation.steps.pick_first")) } else { off }).clicked() {
                let left = self.rows.steps.iter().enumerate().filter(|(i, _)| !picked.contains(i)).map(|(_, step)| step.clone()).collect();
                self.table.selection.set([]);
                out = Some(left);
            }
            let shown = self.picked.clone().unwrap_or_else(|| tr!("simulation.steps.pick_thing").to_string());
            let pick = PickSelect::new(&reading.all, self.picked.as_deref().unwrap_or_default(), &shown, tr!("simulation.steps.pick_thing"));
            if let Some(Picked::Item(name) | Picked::Own(name)) = pick.author_id("ecad.simulation.start.thing").width(PICK_W).show(ui).picked {
                self.picked = Some(name);
            }
        });
        let Some(name) = &self.picked else { return out };
        let mut add = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(space::XS, space::XS);
            let steps = self.rows.fitting(name);
            let names = reading.drawn.names();
            prim::body(ui, &tr!("simulation.script.add_for", name = name.clone()), true);
            if steps.is_empty() {
                prim::body(ui, tr!("simulation.script.nothing_fits"), true);
            }
            for step in steps {
                if ui
                    .add(Button::new(&short(&step, &step.positions(names))).small())
                    .on_hover_text(crate::text::said(&step.sentence_in(names)))
                    .clicked()
                {
                    add = Some(step);
                }
            }
        });
        if let Some(step) = add {
            self.table.selection.set([self.rows.steps.len()]);
            out = Some(self.rows.steps.iter().cloned().chain([step]).collect());
        }
        out
    }
}

impl Rows {
    /// What the positions are called that `step` turns something to.
    fn positions(&self, step: &Step) -> PositionNames {
        self.reading.as_ref().map(|reading| step.positions(reading.drawn.names())).unwrap_or_default()
    }

    /// What can be done at once to the thing called `name`.
    fn fitting(&self, name: &str) -> Vec<Step> {
        let Some(reading) = &self.reading else { return Vec::new() };
        let Some(thing) = reading.drawn.names().find(name) else { return Vec::new() };
        let mut steps = reading.drawn.steps_for(thing);
        steps.retain(|s| matches!(s, Step::Do { action, .. } if !matches!(action, Action::Ramp { .. })));
        steps
    }

    /// The step at `key` with `value` in its cell `col`. `None`: that does not read.
    fn with(&self, key: usize, col: ColumnId, value: &str) -> Option<Step> {
        let at = self.steps.get(key)?;
        let mut out = at.clone();
        match col {
            THING => {
                if let Some(what) = out.what_mut() {
                    *what = value.into();
                }
            }
            DO => {
                let fits = at.what().map(|what| self.fitting(&what.name)).unwrap_or_default();
                if let Some(step) = value.parse::<usize>().ok().and_then(|i| fits.into_iter().nth(i)) {
                    out = step;
                }
            }
            VALUE => return with_value(at, value, &self.positions(at)),
            _ => {}
        }
        Some(out)
    }
}

impl TableSource for Rows {
    type Key = usize;

    fn columns(&self) -> &[Column] {
        &self.cols
    }

    fn keys(&self) -> &[usize] {
        &self.keys
    }

    fn cell(&self, key: usize, col: ColumnId) -> Cell {
        let Some(at) = self.steps.get(key) else { return Cell::Empty };
        match col {
            DO => Cell::Input(verb(at, &self.positions(at))),
            THING => at.what().map_or(Cell::Empty, |what| Cell::Input(what.name.clone())),
            VALUE => value_of(at, &self.positions(at)).map_or(Cell::NotApplicable, Cell::Input),
            WRONG => self.wrong.get(key).cloned().flatten().map_or(Cell::Empty, |why| Cell::Badge(why, Tone::Error)),
            _ => Cell::Empty,
        }
    }

    fn tip(&self, key: usize, col: ColumnId) -> Option<String> {
        self.wrong.get(key).cloned().flatten().filter(|_| col == WRONG)
    }

    fn picks(&self, key: usize, col: ColumnId) -> PickList {
        if col == THING {
            return self.reading.as_ref().map(|r| r.all.clone()).unwrap_or_default();
        }
        let fits = self.steps.get(key).and_then(Step::what).map(|what| self.fitting(&what.name)).unwrap_or_default();
        let items =
            fits.iter().enumerate().map(|(i, s)| PickItem { text: short(s, &self.positions(s)), value: i.to_string(), ..PickItem::default() });
        PickList { items: items.collect(), find: tr!("simulation.steps.find_do").to_string(), ..PickList::default() }
    }
}

/// The value of a step as its cell has it. `None`: it has none.
fn value_of(step: &Step, positions: &PositionNames) -> Option<String> {
    let Step::Do { action, .. } = step else { return None };
    match action {
        Action::Turn { to } => Some(positions.called(*to)),
        Action::Force { to: Some(to) } | Action::Set { to } | Action::Ramp { to, .. } => Some(to.to_string()),
        Action::On
        | Action::Off
        | Action::Press
        | Action::LetGo
        | Action::Trip
        | Action::Reset
        | Action::Cut
        | Action::Mend
        | Action::Lose
        | Action::GiveBack
        | Action::Fail { .. }
        | Action::Force { to: None } => None,
    }
}

/// `step` with the value `text`. `None`: that does not read, or the step has none.
fn with_value(step: &Step, text: &str, positions: &PositionNames) -> Option<Step> {
    let mut out = step.clone();
    let Step::Do { action, .. } = &mut out else { return None };
    match action {
        Action::Turn { to } => *to = positions.place_of(text)?,
        Action::Force { to: Some(to) } | Action::Set { to } | Action::Ramp { to, .. } => *to = read_number(text.split_whitespace().next()?)?,
        Action::On
        | Action::Off
        | Action::Press
        | Action::LetGo
        | Action::Trip
        | Action::Reset
        | Action::Cut
        | Action::Mend
        | Action::Lose
        | Action::GiveBack
        | Action::Fail { .. }
        | Action::Force { to: None } => return None,
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_typed_as_it_is_shown() {
        let none = PositionNames::default();
        let step = |action| Step::Do { action, what: "-A1:AQ0".into() };
        for one in [step(Action::Set { to: 12.5 }), step(Action::Turn { to: 2 })] {
            assert_eq!(with_value(&one, &value_of(&one, &none).unwrap(), &none), Some(one));
        }
        assert_eq!(with_value(&step(Action::Set { to: 0.0 }), "6,5 mA", &none), Some(step(Action::Set { to: 6.5 })));
        assert_eq!((with_value(&step(Action::Turn { to: 0 }), "half", &none), with_value(&step(Action::On), "1", &none)), (None, None));
    }
}
