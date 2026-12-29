//! The form of a setup, that of the project and that of a test alike: the supply that comes in, how devices stand at the start, the sensors
//! that follow a device, and the figures.
//!
//! # Semantics
//! - Each part gives the whole setup back once something was changed in it. Whoever shows the form keeps it.
//! - What does not read, or is outside its range, is refused under its field and changes nothing. What the drawing does not have any more
//!   is said at its row, and stays until a person changes it.

use std::sync::Arc;

use ecad_electrical::circuits::simulation::run::Then;
use ecad_electrical::circuits::simulation::script::{Noted, Wrong};
use ecad_electrical::circuits::simulation::setup::{Breakers, Follower, Place, Setting, Setup};
use ecad_electrical::devices::supply;
use ecad_model::naming::words::{Word, flag};
use ecad_text_macros::{en, tr};
use ecad_widgets::control::TextEntry;
use ecad_widgets::pick::{PickList, PickSelect, Picked};
use ecad_widgets::prim::{self, Button, Segmented, Tone};
use ecad_widgets::table::{Align, Cell, Column, ColumnId, Table, TableEvent, TableSource, Width};
use ecad_widgets::tokens::{size, space};
use eframe::egui::{self, vec2};

use super::step_table::StepTable;
use super::{Reading, low_table, plain_table, renew};
use crate::simulation::panel::read_number;
use crate::simulation::words;
use crate::text::said;

const SENSOR: ColumnId = ColumnId(0);
const FOLLOWS: ColumnId = ColumnId(1);
const AFTER: ColumnId = ColumnId(2);
const THEN: ColumnId = ColumnId(3);
const WRONG: ColumnId = ColumnId(4);
const OFF: ColumnId = ColumnId(5);

const MEANS: ColumnId = ColumnId(0);
const VALUE: ColumnId = ColumnId(1);
const USUAL: ColumnId = ColumnId(2);
const BACK: ColumnId = ColumnId(3);

/// How long a device runs until a sensor that was just added has moved.
const AFTER_MS: u32 = 2_000;
const SUPPLY_W: f32 = 240.0;
const PICK_W: f32 = 200.0;

/// The rows of the sensors.
#[derive(Default)]
struct Sensors {
    cols: Vec<Column>,
    keys: Vec<usize>,
    rows: Vec<Follower>,
    wrong: Vec<Option<String>>,
    reading: Option<Arc<Reading>>,
}

impl TableSource for Sensors {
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
            SENSOR => Cell::Input(at.sensor.name.clone()),
            FOLLOWS => Cell::Input(at.follows.name.clone()),
            AFTER => Cell::Input(format!("{} ms", at.after_ms)),
            THEN => Cell::Input(match at.then {
                Then::On => "on".to_string(),
                Then::Off => "off".to_string(),
                Then::To(to) => to.to_string(),
            }),
            WRONG => self.wrong.get(key).cloned().flatten().map_or(Cell::Empty, |why| Cell::Badge(why, Tone::Error)),
            OFF => Cell::Buttons(vec![tr!("panels.update_3d.take_off").to_string()]),
            _ => Cell::Empty,
        }
    }

    fn tip(&self, key: usize, col: ColumnId) -> Option<String> {
        match col {
            WRONG => self.wrong.get(key).cloned().flatten(),
            THEN => Some(tr!("simulation.settings.then_how").to_string()),
            _ => None,
        }
    }

    fn picks(&self, _key: usize, col: ColumnId) -> PickList {
        let Some(reading) = &self.reading else { return PickList::default() };
        if col == SENSOR { reading.sensors.clone() } else { reading.followed.clone() }
    }
}

impl Sensors {
    /// The sensor at `key` with `value` in its cell `col`.
    fn with(&self, key: usize, col: ColumnId, value: &str) -> Option<Vec<Follower>> {
        let mut rows = self.rows.clone();
        let at = rows.get_mut(key)?;
        let value = value.trim();
        match col {
            SENSOR => at.sensor = value.into(),
            FOLLOWS => at.follows = value.into(),
            AFTER => {
                let ms = read_number(value.trim_end_matches("ms"))?;
                // Within its range.
                at.after_ms = if (0.0..=f64::from(u32::MAX)).contains(&ms) { ms.round() as u32 } else { return None };
            }
            THEN => {
                // A number first: 1 and 0 are values here.
                at.then = match (read_number(value), flag(value)) {
                    (Some(to), _) => Then::To(to),
                    (None, Some(true)) => Then::On,
                    (None, Some(false)) => Then::Off,
                    (None, None) => return None,
                };
            }
            _ => return None,
        }
        Some(rows)
    }
}

/// The rows of the figures.
struct Figures {
    cols: Vec<Column>,
    keys: Vec<usize>,
    /// What each is, where that is not the usual.
    changed: Vec<Option<f64>>,
}

impl TableSource for Figures {
    type Key = usize;

    fn columns(&self) -> &[Column] {
        &self.cols
    }

    fn keys(&self) -> &[usize] {
        &self.keys
    }

    fn cell(&self, key: usize, col: ColumnId) -> Cell {
        let Some(setting) = Setting::ALL.get(key) else { return Cell::Empty };
        let changed = self.changed.get(key).copied().flatten();
        let with_unit = |value: f64| format!("{} {}", words::number(value), setting.unit());
        match col {
            MEANS => Cell::Text(crate::text::label(setting.means()).to_string()),
            VALUE => Cell::Input(with_unit(changed.unwrap_or_else(|| setting.usual()))),
            USUAL => Cell::read(with_unit(setting.usual())),
            BACK if changed.is_some() => Cell::Buttons(vec![tr!("simulation.settings.as_usual").to_string()]),
            _ => Cell::Empty,
        }
    }

    fn tip(&self, key: usize, col: ColumnId) -> Option<String> {
        let setting = Setting::ALL.get(key)?;
        match col {
            MEANS => Some(crate::text::label(setting.means()).to_string()),
            VALUE => {
                let takes = setting.takes();
                Some(tr!("simulation.settings.takes", low = takes.start(), high = takes.end(), unit = setting.unit()))
            }
            _ => None,
        }
    }
}

/// The form between frames.
pub(super) struct Form {
    supply: Option<String>,
    supply_refused: Option<String>,
    start: StepTable,
    sensors: Sensors,
    sensors_table: Table<usize>,
    /// The sensor and the device picked for a new row.
    new_sensor: [Option<String>; 2],
    figures: Figures,
    figures_table: Table<usize>,
    /// The setup it shows and what is wrong with it, on the drawing it was held against.
    shown: Option<(Setup, Arc<Reading>)>,
    wrong: Vec<(Place, Wrong)>,
    /// It is of a single test: what it leaves open is as the settings have it.
    of_test: bool,
}

impl Form {
    /// `salts` tells its tables from those of another form. `of_test`: it is of a single test, and not of the project.
    pub(super) fn new(salts: [&'static str; 3], of_test: bool) -> Form {
        let sensors = Sensors {
            cols: vec![
                Column::pick(SENSOR.0, en!("simulation.settings.sensor"), Width::Initial(110.0)).unsorted(),
                Column::pick(FOLLOWS.0, en!("simulation.settings.follows"), Width::Initial(110.0)).unsorted(),
                Column::set(AFTER.0, en!("simulation.settings.after"), Width::Initial(90.0)).unsorted(),
                Column::set(THEN.0, en!("simulation.settings.then"), Width::Initial(80.0)).unsorted(),
                Column::read(OFF.0, "", Width::Fixed(90.0)).unsorted(),
                Column::read(WRONG.0, "", Width::Remainder).unsorted(),
            ],
            ..Sensors::default()
        };
        let figures = Figures {
            cols: vec![
                Column::read(MEANS.0, en!("heat.what_it_is"), Width::Initial(440.0)).unsorted(),
                Column::set(VALUE.0, en!("settings.sheets.value"), Width::Initial(90.0)).unsorted().align(Align::Right),
                Column::read(USUAL.0, en!("connectors.family.usual"), Width::Initial(80.0)).unsorted().align(Align::Right),
                Column::read(BACK.0, "", Width::Remainder).unsorted(),
            ],
            keys: (0..Setting::ALL.len()).collect(),
            changed: vec![None; Setting::ALL.len()],
        };
        Form {
            supply: None,
            supply_refused: None,
            start: StepTable::of_start(salts[0]),
            sensors,
            sensors_table: plain_table(salts[1], "sensors", en!("simulation.settings.sensors_empty")),
            new_sensor: [None, None],
            figures,
            figures_table: plain_table(salts[2], "figures", ""),
            shown: None,
            wrong: Vec::new(),
            of_test,
        }
    }

    /// Has it show `setup`, held against the drawing where one of the two is another.
    pub(super) fn set(&mut self, setup: &Setup, reading: &Arc<Reading>) {
        if self.shown.as_ref().is_some_and(|(was, on)| was == setup && Arc::ptr_eq(on, reading)) {
            return;
        }
        self.wrong = reading.drawn.wrong_setup(setup);
        let at = |place: Place| self.wrong.iter().find(|(of, _)| *of == place).map(|(_, why)| said(&why.sentence()));
        let start: Vec<Noted> = setup.start.iter().cloned().map(Noted::from).collect();
        let wrong = (0..start.len()).map(|i| at(Place::Start(i))).collect();
        self.sensors.wrong = (0..setup.sensors.len()).map(|i| at(Place::Sensor(i))).collect();
        self.start.set(&start, wrong, Vec::new(), reading, true);
        self.sensors.rows.clone_from(&setup.sensors);
        self.sensors.keys = (0..setup.sensors.len()).collect();
        self.sensors.reading = Some(reading.clone());
        renew(&mut self.sensors_table, &self.sensors);
        self.figures.changed = Setting::ALL.iter().map(|s| setup.figures.get(s).copied()).collect();
        renew(&mut self.figures_table, &self.figures);
        self.shown = Some((setup.clone(), reading.clone()));
    }

    fn setup(&self) -> Setup {
        self.shown.as_ref().map(|(setup, _)| setup.clone()).unwrap_or_default()
    }

    /// The supply that comes in, in a field.
    pub(super) fn supply(&mut self, ui: &mut egui::Ui, id: &str) -> Option<Setup> {
        let mut setup = self.setup();
        let kept = setup.supply.map(|s| s.to_string()).unwrap_or_default();
        let mut text = self.supply.clone().unwrap_or_else(|| kept.clone());
        let name = tr!("simulation.settings.supply");
        let field = TextEntry::new(&mut text, name).author_id(id).placeholder(tr!("simulation.settings.as_drawn"));
        let field = field.width(SUPPLY_W).invalid(self.supply_refused.as_deref()).show(ui);
        if field.changed() {
            (self.supply, self.supply_refused) = (Some(text.clone()), None);
        }
        if !field.lost_focus() {
            return None;
        }
        let typed = self.supply.take()?;
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) || typed.trim() == kept {
            return None;
        }
        setup.supply = if typed.trim().is_empty() {
            None
        } else {
            match supply::read(&typed) {
                Ok(supply) => Some(supply),
                Err(why) => {
                    (self.supply, self.supply_refused) = (Some(typed), Some(why.to_string()));
                    return None;
                }
            }
        };
        Some(setup)
    }

    /// Why the supply typed was refused.
    pub(super) fn supply_refused(&self) -> Option<&str> {
        self.supply_refused.as_deref()
    }

    /// How devices stand at the start.
    pub(super) fn start(&mut self, ui: &mut egui::Ui) -> Option<Setup> {
        let breakers = self.breakers(ui);
        ui.add_space(space::S);
        let changed = self.start.show(ui, true);
        ui.add_space(space::S);
        let Some(start) = self.start.tools(ui).or(changed) else { return breakers };
        Some(Setup { start: start.into_iter().map(|n| n.step).collect(), ..self.setup() })
    }

    /// How all breakers and disconnects stand at the start. The project says nothing where they are on, as is usual; a test only where it
    /// is to begin otherwise than the project has it, or in any case so.
    fn breakers(&self, ui: &mut egui::Ui) -> Option<Setup> {
        let setup = self.setup();
        let usual = (None, tr!("simulation.tests.as_settings"));
        let on = (if self.of_test { Some(Breakers::On) } else { None }, tr!("simulation.settings.breakers_on"));
        let off = (Some(Breakers::Off), tr!("simulation.settings.breakers_off"));
        let all: Vec<_> = self.of_test.then_some(usual).into_iter().chain([on, off]).collect();
        let names: Vec<&str> = all.iter().map(|(_, name)| *name).collect();
        let was = all.iter().position(|(is, _)| *is == setup.breakers).unwrap_or_default();
        let mut at = was;
        Segmented::new(&mut at, &names).name(tr!("simulation.settings.breakers")).show(ui);
        let (breakers, _) = all.get(at).filter(|_| at != was)?;
        Some(Setup { breakers: *breakers, ..setup })
    }

    /// The sensors that follow a device.
    pub(super) fn sensors(&mut self, ui: &mut egui::Ui) -> Option<Setup> {
        let mut out = None;
        for event in low_table(ui, &mut self.sensors_table, &self.sensors) {
            match event {
                TableEvent::Commit { key, col, value } => match self.sensors.with(key, col, &value) {
                    Some(rows) => out = Some(rows),
                    None => {
                        let words = if col == THEN { tr!("simulation.settings.then_how") } else { tr!("simulation.steps.time_reads") };
                        self.sensors_table.refuse(key, col, words);
                    }
                },
                TableEvent::Button { key, .. } => {
                    let rows = self.sensors.rows.iter().enumerate().filter(|(i, _)| *i != key);
                    out = Some(rows.map(|(_, f)| f.clone()).collect());
                }
                TableEvent::Selected(_) | TableEvent::GoTo { .. } | TableEvent::Open(_) | TableEvent::Export(_) => {}
            }
        }
        let reading = self.sensors.reading.clone();
        ui.add_space(space::S);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(space::S, space::S);
            ui.set_min_height(size::CONTROL);
            let Some(reading) = &reading else { return };
            let fields = [
                (tr!("simulation.settings.pick_sensor"), &reading.sensors, "ecad.simulation.sensors.sensor"),
                (tr!("simulation.settings.pick_device"), &reading.followed, "ecad.simulation.sensors.device"),
            ];
            for ((name, list, id), picked) in fields.into_iter().zip(&mut self.new_sensor) {
                let shown = picked.clone().unwrap_or_else(|| name.to_string());
                let pick = PickSelect::new(list, picked.as_deref().unwrap_or_default(), &shown, name).author_id(id).width(PICK_W);
                if let Some(Picked::Item(value) | Picked::Own(value)) = pick.show(ui).picked {
                    *picked = Some(value);
                }
            }
            let button = Button::new(tr!("plc.slot_editor.add")).small();
            let both = if let [Some(sensor), Some(follows)] = &self.new_sensor { Some((sensor.clone(), follows.clone())) } else { None };
            let button = if both.is_some() { button } else { button.disabled(tr!("simulation.settings.pick_both")) };
            if ui.add(button).clicked()
                && let Some((sensor, follows)) = both
            {
                let mut rows = self.sensors.rows.clone();
                // One with a value goes to the high end of its range.
                let takes = reading.drawn.names().find(&sensor).and_then(|thing| reading.drawn.run().circuit().takes(thing));
                let then = takes.map_or(Then::On, |takes| Then::To(takes.high));
                rows.push(Follower { sensor: sensor.into(), follows: follows.into(), after_ms: AFTER_MS, then });
                self.new_sensor = [None, None];
                out = Some(rows);
            }
        });
        Some(Setup { sensors: out?, ..self.setup() })
    }

    /// The figures, each with the usual one beside it.
    pub(super) fn figures(&mut self, ui: &mut egui::Ui) -> Option<Setup> {
        let mut out = None;
        for event in low_table(ui, &mut self.figures_table, &self.figures) {
            let mut setup = self.setup();
            match event {
                TableEvent::Commit { key, col, value } => {
                    let Some(setting) = Setting::ALL.get(key).copied() else { continue };
                    let typed = value.trim().trim_end_matches(setting.unit());
                    let Some(to) = read_number(typed) else {
                        self.figures_table.refuse(key, col, tr!("simulation.settings.no_number"));
                        continue;
                    };
                    let was = setup.clone();
                    if to == setting.usual() {
                        setup.figures.remove(&setting);
                    } else {
                        setup.figures.insert(setting, to);
                    }
                    // What was wrong before is not this figure's fault.
                    match (self.refused(&was), self.refused(&setup)) {
                        (before, Some(why)) if before.as_ref() != Some(&why) => self.figures_table.refuse(key, col, why),
                        _ => out = Some(setup),
                    }
                }
                TableEvent::Button { key, .. } => {
                    if let Some(setting) = Setting::ALL.get(key) {
                        setup.figures.remove(setting);
                        out = Some(setup);
                    }
                }
                TableEvent::Selected(_) | TableEvent::GoTo { .. } | TableEvent::Open(_) | TableEvent::Export(_) => {}
            }
        }
        for (_, why) in self.wrong.iter().filter(|(place, _)| *place == Place::Figures) {
            prim::note(ui, &said(&why.sentence()), Tone::Error);
        }
        out
    }

    /// What is wrong with the figures of `setup`.
    fn refused(&self, setup: &Setup) -> Option<String> {
        let (_, reading) = self.shown.as_ref()?;
        let figures = Setup { figures: setup.figures.clone(), ..Setup::default() };
        reading.drawn.wrong_setup(&figures).into_iter().find(|(place, _)| *place == Place::Figures).map(|(_, why)| said(&why.sentence()))
    }
}

/// `setup` in one line: `supply 400/230 V 3~ 50 Hz, breakers off, turn off -Q11`. `None`: it says nothing.
pub(super) fn summary(setup: &Setup) -> Option<String> {
    let supply = setup.supply.map(|s| tr!("simulation.settings.supply_is", supply = s.to_string()));
    let kinds = setup.kinds.iter().map(crate::simulation::kind::words::given);
    let breakers = setup.breakers.map(|breakers| match breakers {
        Breakers::On => tr!("simulation.settings.breakers_on").to_string(),
        Breakers::Off => tr!("simulation.settings.breakers_off").to_string(),
    });
    let start = setup.start.iter().map(|step| said(&step.sentence()));
    let sensors = setup.sensors.iter().map(|f| {
        let (sensor, device, ms) = (f.sensor.name.clone(), f.follows.name.clone(), f.after_ms);
        match f.then {
            Then::On => tr!("simulation.settings.goes_on", sensor = sensor, ms = ms, device = device),
            Then::Off => tr!("simulation.settings.goes_off", sensor = sensor, ms = ms, device = device),
            Then::To(to) => tr!("simulation.settings.goes_to", sensor = sensor, to = to, ms = ms, device = device),
        }
    });
    let figures = setup.figures.iter().map(|(s, value)| format!("{}: {} {}", crate::text::label(s.means()), words::number(*value), s.unit()));
    let all: Vec<String> = supply.into_iter().chain(kinds).chain(breakers).chain(start).chain(sensors).chain(figures).collect();
    (!all.is_empty()).then(|| all.join(", "))
}
