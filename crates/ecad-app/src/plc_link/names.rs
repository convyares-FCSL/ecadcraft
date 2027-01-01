//! Manage ▸ **PLC**: which variable of the program each channel of the drawing is, how each stands, and what it has now.
//!
//! # Semantics
//! - A name that is picked or typed is stored with the command `plcchannel`, one step to undo. **Use the n suggestions** goes in as what **Connect**
//!   matches does ([`super::matching`]).
//! - One click on the field, or on the arrow beside it, opens the list of the variables the channel can be: those that fit it, the likeliest first,
//!   the other free ones, and grey those that other channels have. A name that is not there can be typed. After a pick the next row that is not joined
//!   is shown.
//! - **While it is live no variable can be changed**, and the names are plain text. A trial that runs beside is no hindrance.
//! - A channel has a switch, which is no part of the project. One that is off is at 0, is neither written nor read, and is left as it is by **Connect**.
//!   A safety channel has none.
//! - The value of a channel is there once it was live. It is grey while it is not: that is the last value.
//! - The column **Checks** has what the checks of the drawing found on the channel, as in the I/O list ([`crate::checks::column`]). How the channel
//!   stands with the PLC is no check, and stands before it.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use ecad_electrical::checks::marks;
use ecad_engine::Project;
use ecad_engine::simulation::Trial;
use ecad_engine::simulation::plc::Now;
use ecad_engine::simulation::plc::channels::{Direction, PlcChannel, PlcNames, Row, Stands, rows};
use ecad_engine::simulation::plc::scale::Scale;
use ecad_engine::simulation::things::Kept as Id;
use ecad_model::{DeviceId, Document};
use ecad_simulation::model::Thing;
use ecad_text_macros::{en, tr};
use ecad_widgets::pick::PickList;
use ecad_widgets::prim::{self, Button, Tone};
use ecad_widgets::table::{Cell, Column, ColumnId, GroupHead, Holds, Table, TableEvent, TableSource, Width};
use ecad_widgets::tokens::{size, space};
use eframe::egui;

use super::line;
use super::marks::Mark;
use super::matching::{Given, called};
use super::offers::{ARROW, OneClick, follow_open, offered};
use super::{Tally, Unmatched, words};
use crate::checks::column::{self, Checked, RowChecks};
use crate::shell::app::App;
use crate::simulation::manage::{Reading, framed, plain_table, renew};
use crate::simulation::words::number;

/// Whether the channel is switched on.
const IS_ON: ColumnId = ColumnId(9);
const CHANNEL: ColumnId = ColumnId(0);
const TEXT: ColumnId = ColumnId(1);
/// Which way the value goes.
const WAY: ColumnId = ColumnId(2);
const VARIABLE: ColumnId = ColumnId(3);
const TYPE: ColumnId = ColumnId(4);
const NOW: ColumnId = ColumnId(5);
const DO: ColumnId = ColumnId(6);
const STANDS: ColumnId = ColumnId(7);
/// What the rows are grouped by, which is no column of its own: what the drawing sends comes first.
const SIDE: ColumnId = ColumnId(8);
/// The arrow that opens the list, beside the field.
const LIST: ColumnId = ColumnId(10);
const INPUTS: &str = "1";
const OUTPUTS: &str = "2";
const TO_PLC: &str = "\u{2192}";
const FROM_PLC: &str = "\u{2190}";

/// A channel, as the table knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct Chan {
    is_output: bool,
    device: DeviceId,
    channel: u32,
}

impl Chan {
    fn of(id: &Id) -> Option<Chan> {
        match id {
            Id::Input { device, channel } => Some(Chan { is_output: false, device: *device, channel: *channel }),
            Id::Output { device, channel } => Some(Chan { is_output: true, device: *device, channel: *channel }),
            Id::Device { .. } | Id::Wire(_) | Id::Mains(_) => None,
        }
    }

    fn id(self) -> Id {
        let Chan { is_output, device, channel } = self;
        if is_output { Id::Output { device, channel } } else { Id::Input { device, channel } }
    }
}

/// What a button of a row does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Does {
    /// Take what is suggested.
    Use,
    Scale,
}

#[derive(Default)]
struct Rows {
    cols: Vec<Column>,
    keys: Vec<Chan>,
    rows: HashMap<Chan, Row>,
    /// What each is called: its address, or its place on its card.
    called: HashMap<Chan, String>,
    scales: Vec<(Id, Scale)>,
    off: BTreeSet<Id>,
    /// What the PLC had last, and what an analogue one is in the circuit.
    now: HashMap<Chan, (Now, Option<String>)>,
    /// The values go both ways now.
    is_live: bool,
    /// The row whose list is open, and what that offers.
    list: Option<(Chan, PickList)>,
    /// What each is, as its checks are looked for.
    places: HashMap<Chan, marks::Row>,
    checks: RowChecks,
}

impl Checked for Rows {
    column::kept!();

    fn row_of(&self, key: Chan) -> marks::Row {
        self.places.get(&key).cloned().unwrap_or_default()
    }

    fn called(&self, key: Chan) -> String {
        self.called.get(&key).cloned().unwrap_or_default()
    }
}

/// A channel as the tiles and rows name it: `Q0.1 Fault`.
pub(super) fn called_on_page(p: &Project, t: &Trial, thing: Thing) -> String {
    format!("{} {}", t.name(thing), p.trial_words(t, thing)).trim_end().to_owned()
}

/// Whether a channel has no variable that the PLC knows.
fn is_missing(stands: &Stands) -> bool {
    match stands {
        Stands::NoName | Stands::SameName(_) | Stands::Missing | Stands::DoesNotFit { .. } | Stands::Constant | Stands::ReadOnly => true,
        Stands::Safety | Stands::NotTried | Stands::Off | Stands::NotChecked | Stands::Matched(_) => false,
    }
}

impl Rows {
    fn does(&self, row: &Row) -> Vec<Does> {
        let scale = row.channel.span.is_some() && !row.channel.is_safety;
        (row.suggestion.is_some() && !self.is_live).then_some(Does::Use).into_iter().chain(scale.then_some(Does::Scale)).collect()
    }

    /// Whether the variable of a row can be changed now.
    fn is_open(&self, row: &Row) -> bool {
        !self.is_live && !row.channel.is_safety
    }

    /// The first row that is not joined, after `last` and then from the top. `last` itself is none.
    fn first_missing(&self, last: Option<Chan>) -> Option<Chan> {
        let from = last.and_then(|last| self.keys.iter().position(|key| *key == last)).map_or(0, |at| at + 1);
        let mut round = self.keys.iter().skip(from).chain(self.keys.iter().take(from)).filter(|key| Some(**key) != last);
        round.find(|key| self.rows.get(key).is_some_and(|row| is_missing(&row.stands))).copied()
    }

    fn name_of(&self, id: &Id) -> Option<String> {
        self.called.get(&Chan::of(id)?).cloned()
    }

    /// `4..20 mA = 0..32767`, for an analogue channel whose variable the PLC has.
    fn scale(&self, row: &Row) -> Option<String> {
        let (Stands::Matched(kind), Some(span)) = (&row.stands, &row.channel.span) else { return None };
        let own = self.scales.iter().find(|(id, _)| *id == row.channel.id).map(|(_, scale)| *scale);
        let scale = own.unwrap_or_else(|| Scale::usual(*kind, span));
        let [[a, b], [c, d]] = [scale.range(), scale.raw()];
        let unit = span.unit.as_ref().map(|unit| format!(" {}", unit.label())).unwrap_or_default();
        Some(format!("{}..{}{unit} = {}..{}", number(a), number(b), number(c), number(d)))
    }

    /// How a row stands, in words and their tone.
    fn stands(&self, key: Chan, row: &Row) -> (String, Tone) {
        if let Some(suggestion) = &row.suggestion {
            let name = suggestion.variable.clone();
            return if row.stands == Stands::Missing {
                (tr!("simulation.plc.suggested_for_missing", name = name), Tone::Warning)
            } else {
                (tr!("simulation.plc.suggested", name = name), Tone::Agent)
            };
        }
        let is_input = row.channel.direction == Direction::ToPlc;
        let says = words::stands(&row.stands, is_input, |id| self.name_of(id));
        match &row.stands {
            Stands::Matched(_) => {
                let (now, reading) = self.now.get(&key).map_or((None, None), |(now, reading)| (Some(now), reading.as_ref()));
                if now.is_some_and(|now| now.beyond.is_some()) {
                    return (tr!("simulation.plc.over_range", scale = self.scale(row).unwrap_or_default()), Tone::Warning);
                }
                let more = [reading.cloned(), self.scale(row)].into_iter().flatten().collect::<Vec<_>>().join("   ");
                (if more.is_empty() { says } else { format!("{says}   {more}") }, Tone::Ok)
            }
            Stands::Safety | Stands::NotTried | Stands::NotChecked | Stands::Off => (says, Tone::Neutral),
            Stands::NoName | Stands::SameName(_) | Stands::Missing | Stands::DoesNotFit { .. } | Stands::Constant | Stands::ReadOnly => {
                (says, Tone::Warning)
            }
        }
    }
}

impl TableSource for Rows {
    type Key = Chan;

    fn columns(&self) -> &[Column] {
        &self.cols
    }

    fn keys(&self) -> &[Chan] {
        &self.keys
    }

    fn cell(&self, key: Chan, col: ColumnId) -> Cell {
        let Some(row) = self.rows.get(&key) else { return Cell::Empty };
        let channel = &row.channel;
        match col {
            // One that can't be joined has no switch, and says why at the end of its row.
            IS_ON if matches!(row.stands, Stands::Safety | Stands::NotTried) => Cell::NotApplicable,
            IS_ON => Cell::Toggle(row.stands != Stands::Off),
            CHANNEL => Cell::Text(self.called.get(&key).cloned().unwrap_or_default()),
            TEXT => Cell::read(channel.text.clone().unwrap_or_default()),
            SIDE => Cell::read(if key.is_output { OUTPUTS } else { INPUTS }),
            WAY => Cell::read(if key.is_output { FROM_PLC } else { TO_PLC }),
            VARIABLE if !self.is_open(row) => Cell::read(channel.variable.clone().unwrap_or_default()),
            VARIABLE => Cell::Input(channel.variable.clone().unwrap_or_else(|| tr!("simulation.plc.pick").to_string())),
            // The open list has an arrow of its own.
            LIST if self.is_open(row) && self.list.as_ref().is_none_or(|(open, _)| *open != key) => Cell::Buttons(vec![ARROW.to_owned()]),
            TYPE => match &row.stands {
                Stands::Matched(kind) => Cell::read(kind.to_string()),
                Stands::DoesNotFit { found } => Cell::Badge(found.clone(), Tone::Error),
                Stands::Safety
                | Stands::NotTried
                | Stands::Off
                | Stands::NoName
                | Stands::SameName(_)
                | Stands::NotChecked
                | Stands::Missing
                | Stands::Constant
                | Stands::ReadOnly => Cell::Empty,
            },
            NOW => match self.now.get(&key) {
                // Where it is live or was, one that is off is at 0.
                _ if row.stands == Stands::Off && !self.now.is_empty() => Cell::read("0"),
                Some((now, _)) if self.is_live => Cell::Text(words::value(now.value)),
                Some((now, _)) => Cell::read(words::value(now.value)),
                None => Cell::Empty,
            },
            DO => {
                let word = |does: Does| match does {
                    Does::Use => tr!("simulation.line.use").to_string(),
                    Does::Scale => tr!("simulation.plc.scale").to_string(),
                };
                let all: Vec<String> = self.does(row).into_iter().map(word).collect();
                if all.is_empty() { Cell::Empty } else { Cell::Buttons(all) }
            }
            STANDS => {
                let (says, tone) = self.stands(key, row);
                if tone == Tone::Neutral { Cell::read(says) } else { Cell::Badge(says, tone) }
            }
            column::CHECKS => self.checks_cell(key),
            _ => Cell::Empty,
        }
    }

    fn tip(&self, key: Chan, col: ColumnId) -> Option<String> {
        let row = self.rows.get(&key)?;
        match col {
            STANDS => Some(self.stands(key, row).0),
            VARIABLE if self.is_live && !row.channel.is_safety => Some(tr!("simulation.plc.live_off_to_change").to_string()),
            VARIABLE => row.channel.variable.clone(),
            IS_ON if row.channel.is_safety => Some(self.stands(key, row).0),
            NOW if !self.is_live && self.now.contains_key(&key) => Some(tr!("simulation.plc.last_value").to_string()),
            TEXT => row.channel.text.clone(),
            _ => None,
        }
    }

    fn picks(&self, key: Chan, _: ColumnId) -> PickList {
        self.list.as_ref().filter(|(open, _)| *open == key).map(|(_, list)| list.clone()).unwrap_or_default()
    }

    fn group_head(&self, group: &str, _: usize) -> Option<GroupHead> {
        let (title, words) = if group == INPUTS {
            (tr!("simulation.plc.inputs"), tr!("simulation.plc.inputs_how"))
        } else {
            (tr!("simulation.plc.outputs"), tr!("simulation.plc.outputs_how"))
        };
        Some(GroupHead { title: title.to_string(), words: words.to_string(), right: String::new() })
    }
}

/// What the rows were read of: the drawing, the names of the PLC, and what is switched off.
type Of = (Arc<Reading>, Option<Arc<PlcNames>>, BTreeSet<Id>);

/// Whose list is to be opened as soon as the table is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToOpen {
    FirstMissing,
    Of(Chan),
}

/// What the channels were last read of: the trial, the changes of the project, the names of the PLC, and what a person says of the channels.
#[derive(PartialEq)]
pub(super) struct Followed {
    trial: Option<u64>,
    is_live: bool,
    changes: u64,
    /// As a number: only whether it is the same list.
    names: Option<usize>,
    own: ecad_engine::simulation::plc::Own,
}

/// The table between frames.
pub(crate) struct Names {
    rows: Rows,
    table: Table<Chan>,
    of: Option<Of>,
    to_open: Option<ToOpen>,
}

impl Default for Names {
    fn default() -> Names {
        let cols = vec![
            Column::read(IS_ON.0, en!("simulation.plc.on"), Width::Fixed(58.0)).unsorted().holds(Holds::Item).stays(),
            Column::read(CHANNEL.0, en!("simulation.plc.channel"), Width::Initial(90.0)).unsorted().holds(Holds::Item).stays(),
            Column::read(TEXT.0, en!("simulation.plc.in_the_drawing"), Width::Initial(230.0)).unsorted().holds(Holds::Description),
            Column::read(WAY.0, "", Width::Fixed(34.0)).unsorted(),
            Column::pick(VARIABLE.0, en!("simulation.plc.variable"), Width::Initial(320.0)).unsorted(),
            Column::read(LIST.0, "", Width::Fixed(42.0)).unsorted(),
            Column::read(TYPE.0, en!("cables.editor.type"), Width::Initial(90.0)).unsorted(),
            Column::read(NOW.0, en!("shell.compare.now"), Width::Initial(90.0)).unsorted(),
            Column::read(DO.0, "", Width::Initial(170.0)).unsorted(),
            Column::read(STANDS.0, "", Width::Remainder).unsorted(),
            column::column().unsorted(),
        ];
        Names {
            rows: Rows { cols, ..Rows::default() },
            table: plain_table("ecad.simulation.plc.names", "names", en!("simulation.plc.no_channels")),
            of: None,
            to_open: None,
        }
    }
}

impl Names {
    /// Has the list of `channel` open, else that of the first that is not joined.
    pub(super) fn open_list(&mut self, channel: Option<&Id>) {
        self.to_open = channel.map_or(Some(ToOpen::FirstMissing), |id| Chan::of(id).map(ToOpen::Of));
    }

    /// Opens the list of `key`, in sight.
    fn open_now(&mut self, key: Chan) {
        self.table.go_to(&self.rows, &[key]);
        self.table.start_edit(&self.rows, key, VARIABLE);
    }

    /// Makes what the open list offers, of `names`.
    fn offer(&mut self, reading: &Reading, names: Option<&PlcNames>) {
        let mut open = self.rows.list.take();
        follow_open(&mut self.table, VARIABLE, &mut open, |key| {
            let channel = &self.rows.rows.get(&key)?.channel;
            Some((offered(channel, &reading.drawn.plc_channels(), names, |id| self.rows.name_of(id)), channel.variable.clone()))
        });
        self.rows.list = open;
    }

    /// Brings the marks of the channels up to date; the row whose checks were asked for.
    pub(crate) fn follow_marks(&mut self, doc: &Document, marks: Option<&marks::Marks>) -> Option<column::Asked> {
        column::follow(&mut self.table, &mut self.rows, doc, marks)
    }

    /// How many names are suggested.
    pub(super) fn suggested(&self) -> usize {
        self.rows.rows.values().filter(|row| row.suggestion.is_some()).count()
    }

    fn set(&mut self, reading: &Arc<Reading>, names: Option<&Arc<PlcNames>>) {
        let off = &self.rows.off;
        let is_same =
            |(was, of, were_off): &Of| Arc::ptr_eq(was, reading) && of.as_ref().map(Arc::as_ptr) == names.map(Arc::as_ptr) && were_off == off;
        if self.of.as_ref().is_some_and(is_same) {
            return;
        }
        let all = reading.drawn.plc_channels();
        let called = |channel: &PlcChannel| {
            let of_circuit = || reading.drawn.rest().thing_of(&channel.id).map(|thing| reading.drawn.rest().name(thing));
            channel.address.clone().or_else(of_circuit).or_else(|| channel.text.clone()).unwrap_or_default()
        };
        let mut rows = rows(&all, names.map(Arc::as_ref), off);
        rows.sort_by_key(|row| row.channel.direction == Direction::FromPlc);
        let keyed: Vec<(Chan, Row)> = rows.into_iter().filter_map(|row| Some((Chan::of(&row.channel.id)?, row))).collect();
        self.rows.keys = keyed.iter().map(|(key, _)| *key).collect();
        self.rows.called = keyed.iter().map(|(key, row)| (*key, called(&row.channel))).collect();
        self.rows.places = keyed.iter().map(|(key, row)| (*key, reading.drawn.checked_as(&row.channel))).collect();
        self.rows.rows = keyed.into_iter().collect();
        self.rows.checks.copied();
        self.rows.list = None;
        renew(&mut self.table, &self.rows);
        self.table.view.set_group(&self.rows, Some(SIDE));
        self.of = Some((reading.clone(), names.cloned(), self.rows.off.clone()));
    }
}

impl App {
    /// Manage ▸ PLC.
    pub(crate) fn plc_part(&mut self, ui: &mut egui::Ui, reading: &Arc<Reading>) {
        let names = self.plc_names();
        let off = self.plc_link.kept.own().off;
        let scales = self.plc_link.kept.scales.clone();
        let last = self.plc_link.now.clone();
        let is_live = self.plc_link.is_joined();
        let read = |t: &ecad_engine::simulation::Trial, id: &Id| t.thing_of(id).and_then(|thing| t.reading(thing));
        let readings: Vec<_> = self.trial(|_, t| last.iter().map(|now| read(t, &now.id).filter(|_| is_live)).collect()).unwrap_or_default();
        let readings = readings.into_iter().chain(std::iter::repeat(None));
        let now = last.into_iter().zip(readings).filter_map(|(now, reading)| {
            let value = now.value.number().and(reading).map(|reading| crate::simulation::words::reading(&reading));
            Some((Chan::of(&now.id)?, (now, value)))
        });
        let table = &mut self.plc_link.names;
        (table.rows.scales, table.rows.off, table.rows.is_live) = (scales, off, is_live);
        table.rows.now = now.collect();
        table.set(reading, names.as_ref());
        let to_open = table.to_open.take().and_then(|to_open| match to_open {
            ToOpen::FirstMissing => table.rows.first_missing(None),
            ToOpen::Of(key) => Some(key),
        });
        if let Some(key) = to_open {
            table.open_now(key);
        }
        if is_live {
            table.table.edit = None;
        }
        let to_pick = self.plc_names_to_pick();
        self.plc_link.names.offer(reading, to_pick.as_deref());
        self.follow_marks();
        let room = ui.available_rect_before_wrap();
        framed(ui, room, "ecad.simulation.plc.names", |ui| self.names_table(ui));
    }

    fn names_table(&mut self, ui: &mut egui::Ui) {
        self.plc_head(ui);
        let (mut did, mut switched) = (None, None);
        // A trial keeps every other table as it is.
        let was = ecad_widgets::table::locked(ui.ctx());
        let why = self.project.clone().and_then(|p| p.read(&mut self.cad.session, |p, _| p.names_refusal()).ok()).flatten();
        ecad_widgets::table::lock_all(ui.ctx(), self.agent.control.person_refusal().or(why).as_deref());
        let mut child =
            ui.new_child(egui::UiBuilder::new().max_rect(ui.available_rect_before_wrap().with_max_y(ui.max_rect().bottom() - size::CONTROL)));
        let table = &mut self.plc_link.names;
        let click = OneClick::before(ui, &table.table);
        let mut events = table.table.show(&mut child, &table.rows);
        let open = click.opens(&table.table, &mut events, VARIABLE, LIST);
        for event in events {
            if table.rows.asks_checks(&event) {
                continue;
            }
            match event {
                TableEvent::Button { col: LIST, .. } => {}
                TableEvent::Commit { key, value, .. } => did = Some((key, value)),
                TableEvent::Button { key, col: IS_ON, .. } => switched = Some(key.id()),
                TableEvent::Button { key, index, .. } => {
                    let Some(row) = table.rows.rows.get(&key) else { continue };
                    match (table.rows.does(row).get(index), &row.suggestion) {
                        (Some(Does::Use), Some(suggestion)) => did = Some((key, suggestion.variable.clone())),
                        (Some(Does::Scale), _) => {
                            let kind = if let Stands::Matched(kind) = row.stands { Some(kind) } else { None };
                            let name = [table.rows.called.get(&key).cloned(), row.channel.text.clone()].into_iter().flatten();
                            let name = name.collect::<Vec<_>>().join("  ");
                            let own = table.rows.scales.iter().find(|(id, _)| *id == key.id()).map(|(_, scale)| *scale);
                            self.plc_link.scaling = super::scale::Scaling::new(key.id(), name, row.channel.span.clone(), kind, own);
                        }
                        (Some(Does::Use), None) | (None, _) => {}
                    }
                }
                TableEvent::Export(what) => crate::workspace::export(ui, what),
                TableEvent::Selected(_) | TableEvent::GoTo { .. } | TableEvent::Open(_) => {}
            }
        }
        if let Some(key) = open {
            table.table.start_edit(&table.rows, key, VARIABLE);
        }
        ecad_widgets::table::lock_all(ui.ctx(), was.as_deref());
        if let Some((key, value)) = did
            && self.name_channel(key, &value)
        {
            // The next one to be matched is in sight.
            let table = &mut self.plc_link.names;
            if let Some(next) = table.rows.first_missing(Some(key)) {
                table.table.go_to(&table.rows, &[next]);
            }
        }
        if let Some(id) = switched {
            let is_off = self.plc_link.kept.off.contains(&id);
            self.switch_channels(&[id], is_off);
        }
        let foot = egui::Rect::from_min_max(egui::pos2(ui.max_rect().left(), ui.max_rect().bottom() - size::CONTROL), ui.max_rect().max);
        ui.new_child(egui::UiBuilder::new().max_rect(foot).layout(egui::Layout::left_to_right(egui::Align::Center))).scope(|ui| {
            prim::note(ui, tr!("simulation.plc.names_how"), Tone::Neutral);
        });
    }

    /// How the PLC stands, and all the switches at once.
    fn plc_head(&mut self, ui: &mut egui::Ui) {
        let mut take = false;
        let plc = &self.plc_link;
        let stand = plc.stand(self.is_trial_going(), self.trial_lags());
        let failed = plc.not_put_back().map(|(title, why)| format!("{title}. {why}"));
        let Tally { matched, of } = plc.tally;
        let (suggested, is_live) = (plc.names.suggested(), plc.is_joined());
        ui.horizontal(|ui| {
            ui.set_min_height(size::CONTROL);
            ui.spacing_mut().item_spacing.x = space::M;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if suggested > 0 && !is_live {
                    take = ui.add(Button::new(&tr!("simulation.plc.use_all", n = suggested))).clicked();
                }
                // Connected alone, the words beside it say so.
                if is_live {
                    prim::read_value(ui, &tr!("simulation.plc.matched_of", n = matched.to_string(), of = of.to_string()));
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let Some(stand) = &stand else {
                        prim::note(ui, tr!("simulation.plc.no_address"), Tone::Neutral);
                        return;
                    };
                    line::head(ui, stand, is_live);
                    let figure = stand.figure_words();
                    if !figure.is_empty() {
                        prim::read_value(ui, &figure);
                    }
                    if let Some(failed) = &failed {
                        prim::note(ui, failed, Tone::Error).on_hover_text(failed);
                    } else {
                        let mut words = stand.words();
                        if is_live && !plc.without_variable().is_empty() {
                            words = format!("{words}. {}", tr!("simulation.plc.line.live_off_to_match"));
                        }
                        prim::note(ui, &words, if stand.tone == Tone::Ok { Tone::Neutral } else { stand.tone }).on_hover_text(&words);
                    }
                });
            });
        });
        let ids: Vec<Id> = {
            let rows = self.plc_link.names.rows.rows.values();
            rows.filter(|row| !matches!(row.stands, Stands::Safety | Stands::NotTried)).map(|row| row.channel.id.clone()).collect()
        };
        let off = ids.iter().filter(|id| self.plc_link.kept.off.contains(id)).count();
        let mut all = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::M;
            let switch = |ui: &mut egui::Ui, words: &str, why: Option<&str>| {
                let button = Button::new(words).small();
                ui.add(if let Some(why) = why { button.disabled(why) } else { button }).clicked()
            };
            if switch(ui, tr!("simulation.plc.all_on"), (off == 0).then(|| tr!("simulation.plc.all_are_on"))) {
                all = Some(true);
            }
            if switch(ui, tr!("simulation.plc.all_off"), (off == ids.len()).then(|| tr!("simulation.plc.all_are_off"))) {
                all = Some(false);
            }
            if let Some(count) = self.plc_link.notice.as_ref().map(|notice| notice.given.len()) {
                prim::note(ui, &tr!("simulation.plc.matched_now", n = count), Tone::Neutral);
                if !is_live && ui.add(Button::new(tr!("simulation.plc.undo")).small()).clicked() {
                    self.undo_matching();
                }
            }
        });
        ui.add_space(space::S);
        if let Some(is_on) = all {
            self.switch_channels(&ids, is_on);
        }
        if take {
            self.use_suggestions();
        }
    }

    /// Switches channels on or off, on this computer.
    pub(super) fn switch_channels(&mut self, ids: &[Id], is_on: bool) {
        self.keep_plc(|kept| kept.switch(ids, is_on));
        self.follow_names();
    }

    /// Holds the channels against the names of the PLC where either changed, or what a person says of them, and has the link work to them.
    pub(super) fn follow_names(&mut self) {
        if !self.is_plc_connected() {
            let plc = &mut self.plc_link;
            (plc.followed, plc.tally) = (None, Tally::default());
            plc.missing.clear();
            return;
        }
        let Some(project) = self.project.clone() else { return };
        let Ok(changes) = project.read(&mut self.cad.session, |p, _| p.change_count()) else { return };
        let names = self.plc_names();
        let plc = &self.plc_link;
        let now = Followed {
            trial: self.trial_serial(),
            is_live: plc.is_joined(),
            changes,
            names: names.as_ref().map(|names| Arc::as_ptr(names).addr()),
            own: plc.kept.own(),
        };
        if plc.followed.as_ref() == Some(&now) {
            return;
        }
        // The circuit is read in Simulation alone. In the PLC workspace the lists are held against the names (`super::listed`).
        if !self.simulation_shown() {
            return;
        }
        let read = self.circuit(|p, t| {
            let channels = t.plc_channels(p);
            let (mut marks, mut unmatched, mut missing, mut tally) = (BTreeMap::new(), Vec::new(), Vec::new(), Tally::default());
            for row in rows(&channels, names.as_deref(), &now.own.off) {
                if matches!(row.stands, Stands::Safety | Stands::NotTried | Stands::Off) {
                    continue;
                }
                tally.of += 1;
                let thing = t.thing_of(&row.channel.id);
                if is_missing(&row.stands) {
                    missing.extend(thing.map(|thing| called_on_page(p, t, thing)));
                }
                if let (Stands::Matched(_), Some(variable)) = (&row.stands, row.channel.variable) {
                    tally.matched += 1;
                    marks.extend(thing.map(|thing| (thing, Mark::Joined(variable))));
                } else if let (Direction::ToPlc, Some(thing), true) = (row.channel.direction, thing, names.is_some()) {
                    let says = words::not_got(&row.stands, |id| t.thing_of(id).map(|thing| t.name(thing)));
                    marks.insert(thing, Mark::NotMatched(says.clone()));
                    unmatched.push(Unmatched { thing, says });
                }
            }
            (channels, marks, unmatched, missing, tally)
        });
        let Some((channels, marks, unmatched, missing, tally)) = read else { return };
        if self.plc_link.is_held {
            self.trial_mut(|p| p.follow_plc(&channels, &now.own));
        }
        let plc = &mut self.plc_link;
        // On the page only what goes over is marked.
        (plc.marks, plc.unmatched) = if now.is_live { (marks, unmatched) } else { Default::default() };
        (plc.tally, plc.missing) = (tally, missing);
        plc.followed = Some(now);
        plc.changes += 1;
    }

    /// Stores the variable of a channel. A blank one takes it away. Whether it was taken.
    fn name_channel(&mut self, key: Chan, variable: &str) -> bool {
        self.end_command();
        let done = self.store_variable(&key.id(), variable);
        if let Err(why) = &done {
            self.plc_link.names.table.refuse(key, VARIABLE, why.to_string());
        }
        done.is_ok()
    }

    /// Takes every name that is suggested.
    fn use_suggestions(&mut self) {
        let rows = &self.plc_link.names.rows;
        let suggested = |key: &Chan| {
            let row = rows.rows.get(key)?;
            Some(Given { id: key.id(), called: called(&row.channel), variable: row.suggestion.as_ref()?.variable.clone() })
        };
        let given: Vec<Given> = rows.keys.iter().filter_map(suggested).collect();
        self.name_channels(&given);
    }
}
