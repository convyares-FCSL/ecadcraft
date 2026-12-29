//! **Given kinds**: what a person said that devices are, in the settings and in the test that is open.
//!
//! # Semantics
//! - A row a kind, with how many devices it is for. One that does not fit the drawing any more says why, and changes nothing there.
//! - One of the test is heard where the settings say nothing. Its form has the way to take it over into them.

use std::sync::Arc;

use ecad_electrical::circuits::simulation::script::Script;
use ecad_electrical::circuits::simulation::setup::Setup;
use ecad_electrical::circuits::simulation::setup::kinds::{GivenKind, Of};
use ecad_model::DeviceId;
use ecad_text_macros::{en, tr};
use ecad_widgets::prim::Tone;
use ecad_widgets::table::{Cell, Column, ColumnId, Table, TableEvent, TableSource, Width};
use eframe::egui;

use super::{Reading, low_table, named, plain_table, renew};
use crate::shell::app::App;
use crate::simulation::kind::words;
use crate::text::said;

const FOR: ColumnId = ColumnId(0);
const KIND: ColumnId = ColumnId(1);
const DO: ColumnId = ColumnId(2);
const SAYS: ColumnId = ColumnId(3);
const DO_W: f32 = 170.0;

struct Row {
    kind: GivenKind,
    /// The test that says it. `None`: the settings do.
    of_test: Option<String>,
    /// The devices it is for.
    devices: Vec<DeviceId>,
    wrong: Option<String>,
}

#[derive(Default)]
struct Rows {
    cols: Vec<Column>,
    keys: Vec<usize>,
    rows: Vec<Row>,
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
        let Some(at) = self.rows.get(key) else { return Cell::Empty };
        match col {
            FOR => Cell::Text(match &at.kind.of {
                Of::Device(held) => held.name.clone(),
                Of::Symbol(name) => tr!("simulation.kind.symbol_n", name = name.clone(), n = at.devices.len()),
            }),
            KIND => Cell::read(words::functions(&at.kind)),
            DO => {
                let change = tr!("simulation.tests.change_setup").to_string();
                // One whose device is gone can only be taken off.
                let change = (!at.devices.is_empty()).then_some(change);
                Cell::Buttons(change.into_iter().chain([tr!("panels.update_3d.take_off").to_string()]).collect())
            }
            SAYS => match (&at.wrong, &at.of_test) {
                (Some(why), _) => Cell::Badge(why.clone(), Tone::Error),
                (None, Some(test)) => Cell::read(tr!("simulation.kind.by_test", test = named(test).to_string())),
                (None, None) => Cell::Empty,
            },
            _ => Cell::Empty,
        }
    }

    fn tip(&self, key: usize, col: ColumnId) -> Option<String> {
        self.rows.get(key).filter(|_| col == SAYS)?.wrong.clone()
    }
}

/// The table between frames.
pub(super) struct Given {
    rows: Rows,
    table: Table<usize>,
    /// What it was read of: the kinds of the settings, those of the test with its name, and the drawing.
    of: Option<(Vec<GivenKind>, Vec<GivenKind>, String, Arc<Reading>)>,
}

impl Default for Given {
    fn default() -> Given {
        let cols = vec![
            Column::read(FOR.0, en!("workspace.detail.for"), Width::Initial(190.0)).unsorted(),
            Column::read(KIND.0, en!("simulation.kind.kind"), Width::Initial(190.0)).unsorted(),
            Column::read(DO.0, "", Width::Initial(DO_W)).unsorted(),
            Column::read(SAYS.0, "", Width::Remainder).unsorted(),
        ];
        Given {
            rows: Rows { cols, ..Rows::default() },
            table: plain_table("ecad.simulation.given", "kinds", en!("simulation.kind.none_given")),
            of: None,
        }
    }
}

impl Given {
    fn set(&mut self, own: &[GivenKind], script: &Script, reading: &Arc<Reading>) {
        let of_test = &script.setup.kinds;
        let is_as_it_was = self
            .of
            .as_ref()
            .is_some_and(|(was, was_test, name, on)| was == own && was_test == of_test && *name == script.test && Arc::ptr_eq(on, reading));
        if is_as_it_was {
            return;
        }
        let row = |kind: &GivenKind, of_test: Option<String>| Row {
            devices: reading.drawn.devices_for(&kind.of),
            wrong: reading.drawn.wrong_in(kind).first().map(|why| said(&why.sentence())),
            kind: kind.clone(),
            of_test,
        };
        let is_new = |kind: &&GivenKind| !own.iter().any(|o| o.of.is(&kind.of));
        let more = of_test.iter().filter(is_new).map(|k| row(k, Some(script.test.clone())));
        self.rows.rows = own.iter().map(|k| row(k, None)).chain(more).collect();
        self.rows.keys = (0..self.rows.rows.len()).collect();
        renew(&mut self.table, &self.rows);
        self.of = Some((own.to_vec(), of_test.clone(), script.test.clone(), reading.clone()));
    }
}

impl App {
    /// The table of the given kinds, and what its buttons do.
    pub(super) fn given_kinds(&mut self, ui: &mut egui::Ui, reading: &Arc<Reading>) {
        let own = self.simulation_view().setup.kinds;
        let given = &mut self.simulation.manage.settings.given;
        given.set(&own, self.simulation.script.script(), reading);
        let (mut change, mut off) = (None, None);
        for event in low_table(ui, &mut given.table, &given.rows) {
            match event {
                TableEvent::Button { key, index, .. } => {
                    let Some(row) = given.rows.rows.get(key) else { continue };
                    match row.devices.first().filter(|_| index == 0) {
                        Some(device) => change = Some(*device),
                        None => off = Some((row.kind.of.clone(), row.of_test.is_some())),
                    }
                }
                TableEvent::Open(key) => change = given.rows.rows.get(key).and_then(|row| row.devices.first()).copied(),
                TableEvent::Selected(_) | TableEvent::GoTo { .. } | TableEvent::Commit { .. } | TableEvent::Export(_) => {}
            }
        }
        if let Some(device) = change {
            self.open_kind(device);
        }
        match off {
            Some((of, false)) => {
                let mut setup = self.simulation_view().setup;
                setup.kinds.retain(|k| !k.of.is(&of));
                self.set_settings(setup);
            }
            // The test is not changed while it runs.
            Some((of, true)) if self.simulation.script.at.is_none() => {
                let script = self.simulation.script.script().clone();
                let kinds = script.setup.kinds.iter().filter(|k| !k.of.is(&of)).cloned().collect();
                self.set_script(Script { setup: Setup { kinds, ..script.setup.clone() }, ..script });
            }
            Some((_, true)) | None => {}
        }
    }
}
