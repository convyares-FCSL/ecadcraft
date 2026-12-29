//! Steps in a table: those of a test, and those a circuit begins with. What is done, to what, the value, the time and the note, each in a
//! cell of its own that can be typed over.
//!
//! # Semantics
//! - What fits a thing comes from the engine ([`ecad_engine::simulation::drawn::Drawn::steps_for`]); nothing is offered beside that.
//! - A value and a time are typed as they are shown. What does not read is refused under its cell, and the step stays.
//! - A row says what is wrong with its step, else how it went last.

use std::sync::Arc;

use ecad_electrical::circuits::simulation::script::{Action, Check, Expect, Is, Measure, Noted, Step};
use ecad_model::naming::words::Word;
use ecad_text_macros::{en, tr};
use ecad_widgets::pick::{PickItem, PickList, PickSelect, Picked};
use ecad_widgets::prim::{self, Button, Tone};
use ecad_widgets::table::{Cell, Column, ColumnId, Landing, MenuItem, Table, TableEvent, TableSource, Width};
use ecad_widgets::tokens::{size, space};
use eframe::egui::{self, vec2};

use super::{Reading, plain_table, renew};
use crate::simulation::panel::read_number;
use crate::simulation::sentence::{Piece, pieces, short};

const NUMBER: ColumnId = ColumnId(0);
const DO: ColumnId = ColumnId(1);
const THING: ColumnId = ColumnId(2);
const VALUE: ColumnId = ColumnId(3);
const TIME: ColumnId = ColumnId(4);
const NOTE: ColumnId = ColumnId(5);
const WENT: ColumnId = ColumnId(6);
/// The value of what waits, in the list of what can be done.
const WAIT: &str = "wait";
/// How long a step waits that was just added.
const WAIT_MS: u32 = 500;
/// The width of the field a thing is picked in.
const PICK_W: f32 = 280.0;

/// What was typed in a cell does not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unread {
    Value,
    Time,
}

impl Unread {
    /// How it is typed.
    fn how(self) -> &'static str {
        match self {
            Unread::Value => tr!("simulation.steps.value_reads"),
            Unread::Time => tr!("simulation.steps.time_reads"),
        }
    }
}

/// How a step went: whether it was done, and when or what was found.
pub(super) type Went = Option<(bool, String)>;

/// The rows.
#[derive(Default)]
struct Rows {
    cols: Vec<Column>,
    keys: Vec<usize>,
    steps: Vec<Noted>,
    /// What is wrong with each.
    wrong: Vec<Option<String>>,
    went: Vec<Went>,
    reading: Option<Arc<Reading>>,
    /// Steps that take no time.
    is_start: bool,
    can_change: bool,
}

/// A table of steps between frames.
pub(super) struct StepTable {
    rows: Rows,
    pub(super) table: Table<usize>,
    /// The thing picked to add a step for, by its name.
    picked: Option<String>,
}

impl StepTable {
    /// Of a test.
    pub(super) fn of_test() -> StepTable {
        let mut table = plain_table("ecad.simulation.tests.steps", "steps", en!("simulation.steps.none"));
        table.row_drop = true;
        let cols = vec![
            Column::read(NUMBER.0, "", Width::Fixed(34.0)).unsorted(),
            Column::pick(DO.0, en!("simulation.steps.do"), Width::Initial(130.0)).unsorted(),
            Column::pick(THING.0, en!("simulation.steps.thing"), Width::Initial(150.0)).unsorted(),
            Column::set(VALUE.0, en!("settings.sheets.value"), Width::Initial(150.0)).unsorted(),
            Column::set(TIME.0, en!("simulation.steps.time"), Width::Initial(200.0)).unsorted(),
            Column::set(NOTE.0, en!("simulation.script.note"), Width::Initial(190.0)).unsorted(),
            Column::read(WENT.0, en!("simulation.steps.went"), Width::Remainder).unsorted(),
        ];
        StepTable { rows: Rows { cols, ..Rows::default() }, table, picked: None }
    }

    /// Of how devices stand at the start.
    pub(super) fn of_start(salt: &'static str) -> StepTable {
        let table = plain_table(salt, "start", en!("simulation.settings.start_empty"));
        let cols = vec![
            Column::pick(THING.0, en!("commands.actions.device"), Width::Initial(150.0)).unsorted(),
            Column::pick(DO.0, en!("simulation.settings.starts"), Width::Initial(130.0)).unsorted(),
            Column::set(VALUE.0, en!("settings.sheets.value"), Width::Initial(90.0)).unsorted(),
            Column::read(WENT.0, "", Width::Remainder).unsorted(),
        ];
        StepTable { rows: Rows { cols, is_start: true, ..Rows::default() }, table, picked: None }
    }

    /// Has it show `steps`, where something is new.
    pub(super) fn set(&mut self, steps: &[Noted], wrong: Vec<Option<String>>, went: Vec<Went>, reading: &Arc<Reading>, can_change: bool) {
        let r = &mut self.rows;
        let is_same_drawing = r.reading.as_ref().is_some_and(|was| Arc::ptr_eq(was, reading));
        if is_same_drawing && r.steps == steps && r.wrong == wrong && r.went == went && r.can_change == can_change && self.table.built() {
            return;
        }
        (r.steps, r.wrong, r.went, r.can_change) = (steps.to_vec(), wrong, went, can_change);
        r.keys = (0..steps.len()).collect();
        r.reading = Some(reading.clone());
        renew(&mut self.table, &self.rows);
    }

    pub(super) fn count(&self) -> usize {
        self.rows.steps.len()
    }

    /// Draws it, `low` among other things or in all the room there is. The steps, once they were changed.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, low: bool) -> Option<Vec<Noted>> {
        let events = if low { super::low_table(ui, &mut self.table, &self.rows) } else { self.table.show(ui, &self.rows) };
        let mut out = None;
        for event in events {
            match event {
                TableEvent::Commit { key, col, value } => match self.rows.with(key, col, &value) {
                    Ok(step) => {
                        let mut steps = self.rows.steps.clone();
                        if let Some(at) = steps.get_mut(key) {
                            *at = step;
                        }
                        out = Some(steps);
                    }
                    Err(why) => self.table.refuse(key, col, why.how()),
                },
                TableEvent::Selected(_) | TableEvent::GoTo { .. } | TableEvent::Open(_) | TableEvent::Button { .. } => {}
                TableEvent::Export(what) => crate::workspace::export(ui, what),
            }
        }
        if let Some((from, Some(to))) = self.table.take_dropped() {
            out = self.moved(from, to).or(out);
        }
        match self.table.take_menu() {
            Some((at, 0)) => out = at.checked_sub(1).and_then(|to| self.moved(at, to)).or(out),
            Some((at, 1)) => out = self.moved(at, at + 1).or(out),
            Some((at, _)) => out = self.without(&[at]).or(out),
            None => {}
        }
        out
    }

    /// The buttons under a table: what moves and takes off the steps that are picked, and what adds one. The steps, once changed.
    pub(super) fn tools(&mut self, ui: &mut egui::Ui) -> Option<Vec<Noted>> {
        let mut out = None;
        let picked: Vec<usize> = self.table.selection.keys().iter().copied().filter(|k| *k < self.count()).collect();
        let reading = self.rows.reading.clone()?;
        let mut add = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(space::S, space::S);
            ui.set_min_height(size::CONTROL);
            let none = tr!("simulation.steps.pick_first");
            let button = |ui: &mut egui::Ui, words: &str, can: bool| {
                let b = Button::new(words).small();
                ui.add(if can { b } else { b.disabled(none) }).clicked()
            };
            if !self.rows.is_start {
                let one = if let [one] = picked.as_slice() { Some(*one) } else { None };
                let up = one.and_then(|i| Some((i, i.checked_sub(1)?)));
                let down = one.map(|i| (i, i + 1)).filter(|(_, to)| *to < self.count());
                if button(ui, tr!("shell.ribbon.move_up"), up.is_some()) {
                    out = up.and_then(|(from, to)| self.moved(from, to));
                }
                if button(ui, tr!("shell.ribbon.move_down"), down.is_some()) {
                    out = down.and_then(|(from, to)| self.moved(from, to));
                }
            }
            if button(ui, tr!("panels.update_3d.take_off"), !picked.is_empty()) {
                out = self.without(&picked);
            }
            if !self.rows.is_start && ui.add(Button::new(tr!("simulation.script.add_wait")).small()).clicked() {
                add = Some(Step::Wait { ms: WAIT_MS });
            }
            let shown = self.picked.clone().unwrap_or_else(|| tr!("simulation.steps.pick_thing").to_string());
            let pick = PickSelect::new(&reading.all, self.picked.as_deref().unwrap_or_default(), &shown, tr!("simulation.steps.pick_thing"));
            let id = if self.rows.is_start { "ecad.simulation.start.thing" } else { "ecad.simulation.steps.thing" };
            if let Some(Picked::Item(name) | Picked::Own(name)) = pick.author_id(id).width(PICK_W).show(ui).picked {
                self.picked = Some(name);
            }
        });
        if let Some(name) = &self.picked {
            let steps = self.rows.fitting(name);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(space::XS, space::XS);
                prim::body(ui, &tr!("simulation.script.add_for", name = name.clone()), true);
                if steps.is_empty() {
                    prim::body(ui, tr!("simulation.script.nothing_fits"), true);
                }
                for step in steps {
                    if ui.add(Button::new(&short(&step)).small()).on_hover_text(step.to_string()).clicked() {
                        add = Some(step);
                    }
                }
            });
        }
        if let Some(step) = add {
            let mut steps = self.rows.steps.clone();
            // After the one that is picked, else at the end.
            let at = picked.last().filter(|_| !self.rows.is_start).map_or(steps.len(), |i| i + 1);
            steps.insert(at.min(steps.len()), step.into());
            self.table.selection.set([at]);
            out = Some(steps);
        }
        out
    }

    fn moved(&mut self, from: usize, to: usize) -> Option<Vec<Noted>> {
        let mut steps = self.rows.steps.clone();
        if from == to || from >= steps.len() || to >= steps.len() {
            return None;
        }
        let step = steps.remove(from);
        steps.insert(to, step);
        self.table.selection.set([to]);
        Some(steps)
    }

    fn without(&mut self, places: &[usize]) -> Option<Vec<Noted>> {
        let left = self.rows.steps.iter().enumerate().filter(|(i, _)| !places.contains(i)).map(|(_, s)| s.clone()).collect();
        self.table.selection.set([]);
        Some(left)
    }
}

impl Rows {
    /// The steps that fit the thing called `name`.
    fn fitting(&self, name: &str) -> Vec<Step> {
        let Some(reading) = &self.reading else { return Vec::new() };
        let Some(thing) = reading.drawn.names().find(name) else { return Vec::new() };
        let mut steps = reading.drawn.steps_for(thing);
        if self.is_start {
            // A circuit begins at once.
            steps.retain(|s| matches!(s, Step::Do { action, .. } if !matches!(action, Action::Ramp { .. })));
        }
        steps
    }

    /// The step at `key` with `value` in its cell `col`.
    fn with(&self, key: usize, col: ColumnId, value: &str) -> Result<Noted, Unread> {
        let Some(at) = self.steps.get(key) else { return Err(Unread::Value) };
        let mut out = at.clone();
        match col {
            NOTE => out.note = Some(value.trim().to_string()).filter(|n| !n.is_empty()),
            THING => match &mut out.step {
                Step::Do { what, .. } | Step::Check(Check { what, .. }) => *what = value.to_string(),
                Step::Wait { .. } => {}
            },
            DO => {
                let fits = name_of(&at.step).map(|name| self.fitting(name)).unwrap_or_default();
                if let Some(step) = value.parse::<usize>().ok().and_then(|i| fits.into_iter().nth(i)) {
                    out.step = step;
                }
            }
            VALUE => out.step = with_value(&at.step, value).ok_or(Unread::Value)?,
            TIME => out.step = with_time(&at.step, value).ok_or(Unread::Time)?,
            _ => {}
        }
        Ok(out)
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
        let set = |text: String| if self.can_change { Cell::Input(text) } else { Cell::read(text) };
        match col {
            NUMBER => Cell::read((key + 1).to_string()),
            DO => set(verb(&at.step)),
            THING => name_of(&at.step).map_or(Cell::Empty, |name| set(name.to_string())),
            VALUE => value_of(&at.step).map_or(Cell::Empty, set),
            TIME => time_of(&at.step).map_or(Cell::Empty, set),
            NOTE => set(at.note.clone().unwrap_or_default()),
            WENT => match (self.wrong.get(key).cloned().flatten(), self.went.get(key).cloned().flatten()) {
                (Some(why), _) => Cell::Badge(why, Tone::Error),
                (None, Some((ok, words))) => Cell::Badge(words, if ok { Tone::Ok } else { Tone::Error }),
                (None, None) => Cell::Empty,
            },
            _ => Cell::Empty,
        }
    }

    fn tip(&self, key: usize, col: ColumnId) -> Option<String> {
        match col {
            WENT => self.wrong.get(key).cloned().flatten().or_else(|| Some(self.went.get(key)?.as_ref()?.1.clone())),
            TIME => Some(tr!("simulation.steps.time_how").to_string()),
            VALUE => Some(tr!("simulation.steps.value_how").to_string()),
            _ => None,
        }
    }

    fn picks(&self, key: usize, col: ColumnId) -> PickList {
        let Some(at) = self.steps.get(key) else { return PickList::default() };
        if col == THING {
            return self.reading.as_ref().map(|r| r.all.clone()).unwrap_or_default();
        }
        let item = |text: String, value: String| PickItem { text, value, ..PickItem::default() };
        let items = match name_of(&at.step) {
            Some(name) => self.fitting(name).iter().enumerate().map(|(i, s)| item(short(s), i.to_string())).collect(),
            None => vec![item(verb(&at.step), WAIT.to_string())],
        };
        PickList { items, find: tr!("simulation.steps.find_do").to_string(), ..PickList::default() }
    }

    fn has_row_menu(&self) -> bool {
        self.can_change && !self.is_start
    }

    fn row_menu(&self, key: usize) -> Vec<MenuItem> {
        if !self.has_row_menu() {
            return Vec::new();
        }
        let item = |label: &str, can: bool| MenuItem { label: label.to_string(), greyed: (!can).then(String::new), key: None };
        vec![
            item(tr!("shell.ribbon.move_up"), key > 0),
            item(tr!("shell.ribbon.move_down"), key + 1 < self.steps.len()),
            item(tr!("panels.update_3d.take_off"), true),
        ]
    }

    fn drop_onto(&self, key: usize, onto: Option<usize>) -> Landing {
        match onto {
            Some(to) if self.can_change && to != key => Landing::There(tr!("simulation.steps.drop_here", n = to + 1)),
            Some(_) | None => Landing::Nowhere(String::new()),
        }
    }
}

/// What a step is about. `None`: it waits.
fn name_of(step: &Step) -> Option<&str> {
    match step {
        Step::Do { what, .. } | Step::Check(Check { what, .. }) => Some(what),
        Step::Wait { .. } => None,
    }
}

/// The first words of its sentence: `press`, `turn on`, `check`.
fn verb(step: &Step) -> String {
    match pieces(step).into_iter().next() {
        Some(Piece::Words(words)) => words,
        Some(Piece::Name(_) | Piece::Number(..)) | None => String::new(),
    }
}

/// The value of a step as its cell has it.
fn value_of(step: &Step) -> Option<String> {
    match step {
        Step::Do { action, .. } => match action {
            Action::Turn { to } => Some(to.to_string()),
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
        },
        Step::Wait { .. } => None,
        Step::Check(check) => {
            let figure = |side: &str, of: Measure, than: f64| {
                let named = if of == Measure::Value { String::new() } else { format!("{} ", of.word()) };
                format!("{named}{side} {than} {}", of.unit()).trim_end().to_string()
            };
            Some(match check.expect {
                Expect::Is(is) => is.word().replace('_', " "),
                Expect::Above { of, than } => figure("above", of, than),
                Expect::Below { of, than } => figure("below", of, than),
            })
        }
    }
}

/// `step` with the value `text`. `None`: that does not read, or the step has none.
fn with_value(step: &Step, text: &str) -> Option<Step> {
    let mut out = step.clone();
    match &mut out {
        Step::Do { action, .. } => match action {
            Action::Turn { to } => *to = text.trim().parse().ok()?,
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
        },
        Step::Wait { .. } => return None,
        Step::Check(check) => check.expect = expect(text, check.expect)?,
    }
    Some(out)
}

/// `on`, `no notice`, `above 5`, `speed above 99 %`. A figure that is not named is the one it `was`.
fn expect(text: &str, was: Expect) -> Option<Expect> {
    let text = text.trim().to_lowercase();
    if let Some(is) = Is::parse(&text.replace(' ', "_")) {
        return Some(Expect::Is(is));
    }
    let mut words = text.split_whitespace().peekable();
    let named = words.peek().and_then(|w| Measure::parse(w));
    if named.is_some() {
        words.next();
    }
    let of = named.unwrap_or(match was {
        Expect::Above { of, .. } | Expect::Below { of, .. } => of,
        Expect::Is(_) => Measure::Value,
    });
    let side = words.next()?;
    let than = read_number(words.next()?.trim_end_matches('%'))?;
    match side {
        "above" => Some(Expect::Above { of, than }),
        "below" => Some(Expect::Below { of, than }),
        _ => None,
    }
}

/// The time of a step as its cell has it.
fn time_of(step: &Step) -> Option<String> {
    match step {
        Step::Do { action: Action::Ramp { over_ms, .. }, .. } => Some(format!("{over_ms} ms")),
        Step::Do { .. } => None,
        Step::Wait { ms } => Some(format!("{ms} ms")),
        Step::Check(check) => {
            let within = check.within_ms.map(|ms| format!("within {ms} ms"));
            let stays = check.for_ms.map(|ms| format!("for {ms} ms"));
            Some(within.into_iter().chain(stays).collect::<Vec<_>>().join(", "))
        }
    }
}

/// `step` with the time `text`. `None`: that does not read, or the step takes none.
fn with_time(step: &Step, text: &str) -> Option<Step> {
    let mut out = step.clone();
    let times = times(text)?;
    match &mut out {
        Step::Do { action: Action::Ramp { over_ms: ms, .. }, .. } | Step::Wait { ms } => {
            let [(None, time)] = times.as_slice() else { return None };
            *ms = *time;
        }
        Step::Do { .. } => return None,
        Step::Check(check) => {
            (check.within_ms, check.for_ms) = (None, None);
            for (kind, ms) in times {
                match kind {
                    Some(Stays) => check.for_ms = Some(ms),
                    None => check.within_ms = Some(ms),
                }
            }
        }
    }
    Some(out)
}

/// The time is one that something stays so.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stays;

/// `within 200 ms, for 0.5 s`: each time in milliseconds. A bare number is milliseconds. `None`: it does not read.
fn times(text: &str) -> Option<Vec<(Option<Stays>, u32)>> {
    let mut out = Vec::new();
    // A comma between two digits is a decimal one.
    let parts = text.to_lowercase().replace(", ", " ").replace("ms", " ms ").replace("within", " within ").replace("for", " for ");
    let mut words = parts.split_whitespace().peekable();
    while let Some(word) = words.next() {
        let (kind, number) = match word {
            "within" => (None, words.next()?),
            "for" => (Some(Stays), words.next()?),
            _ => (None, word),
        };
        let bare = number.trim_end_matches('s');
        let is_seconds = bare.len() < number.len() || words.peek() == Some(&"s");
        if matches!(words.peek(), Some(&"ms" | &"s")) {
            words.next();
        }
        let ms = read_number(bare)? * if is_seconds { 1000.0 } else { 1.0 };
        if !(0.0..=f64::from(u32::MAX)).contains(&ms) {
            return None;
        }
        // Within its range.
        out.push((kind, ms.round() as u32));
    }
    let is_once = |of: Option<Stays>| out.iter().filter(|(kind, _)| *kind == of).count() <= 1;
    (is_once(None) && is_once(Some(Stays))).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_and_a_time_are_typed_as_they_are_shown() {
        let check =
            |expect: Expect, within_ms: Option<u32>, for_ms: Option<u32>| Step::Check(Check { what: "-K1".into(), expect, within_ms, for_ms });
        let on = check(Expect::Is(Is::On), Some(200), Some(500));
        let fast = check(Expect::Above { of: Measure::Speed, than: 99.0 }, None, None);
        assert_eq!((value_of(&on).as_deref(), time_of(&on).as_deref()), (Some("on"), Some("within 200 ms, for 500 ms")));
        assert_eq!(value_of(&fast).as_deref(), Some("speed above 99 %"));
        for step in [&on, &fast] {
            assert_eq!(with_value(step, &value_of(step).unwrap()).as_ref(), Some(step));
            assert_eq!(with_time(step, &time_of(step).unwrap()).as_ref(), Some(step));
        }
        assert_eq!(with_value(&on, "No notice"), Some(check(Expect::Is(Is::NoNotice), Some(200), Some(500))));
        assert_eq!(with_value(&fast, "below 5"), Some(check(Expect::Below { of: Measure::Speed, than: 5.0 }, None, None)));
        assert_eq!(with_time(&on, "1.5 s"), Some(check(Expect::Is(Is::On), Some(1500), None)));
        assert_eq!(with_time(&on, "for 2s"), Some(check(Expect::Is(Is::On), None, Some(2000))));
        assert_eq!(with_time(&Step::Wait { ms: 1 }, "0,5 s"), Some(Step::Wait { ms: 500 }));
        for wrong in ["soon", "within", "10 20", "for 1 for 2", "-5"] {
            assert_eq!(with_time(&on, wrong), None, "{wrong}");
        }
        assert_eq!((with_value(&on, "above"), with_value(&on, "asleep"), with_time(&Step::Wait { ms: 1 }, "")), (None, None, None));
    }
}
