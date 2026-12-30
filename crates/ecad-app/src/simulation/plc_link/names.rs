//! Manage ▸ **PLC**: which variable of the program each channel of the drawing is, how each stands, and what it has now.
//!
//! # Semantics
//! - A name that is picked or typed is stored with the command `plcchannel`, one step to undo. **Use the n suggestions** is one step too: they go in
//!   as a list does (`importlist`), but for the channels of a slot that is in no node, which take a step each.
//! - The drawing can't be changed while a trial runs, so a name is refused then, with the way to stop it above the table. The names of the PLC are
//!   read without a trial, and stay after one.
//! - The value of a channel is there while the trial is joined.

use std::collections::HashMap;
use std::sync::Arc;

use ecad_electrical::commands::input::TextOrNumber;
use ecad_electrical::lists::columns::{ListField, ListKind};
use ecad_electrical::lists::commands::{Importlist, ImportlistParams};
use ecad_electrical::plc::commands::channel::{Plcchannel, PlcchannelParams};
use ecad_electrical::plc::{channels, node};
use ecad_engine::simulation::plc::channels::{Direction, PlcChannel, PlcNames, Row, Stands, rows};
use ecad_engine::simulation::plc::scale::Scale;
use ecad_engine::simulation::plc::{LinkState, Now};
use ecad_engine::simulation::things::Kept as Id;
use ecad_model::{DeviceId, Document};
use ecad_plc_link::plc::VariableKind;
use ecad_plc_link::value::ValueType;
use ecad_text_macros::{en, tr};
use ecad_widgets::pick::{Own, PickItem, PickList};
use ecad_widgets::prim::{self, Button, Tone};
use ecad_widgets::table::{Cell, Column, ColumnId, GroupHead, Table, TableEvent, TableSource, Width};
use ecad_widgets::tokens::{size, space};
use eframe::egui;

use super::words;
use crate::commands::ribbon::PlcLinkRun;
use crate::shell::app::App;
use crate::simulation::manage::{Reading, framed, plain_table, renew};
use crate::simulation::words::number;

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
    /// What the PLC has, and what an analogue one is in the circuit.
    now: HashMap<Chan, (Now, Option<String>)>,
    /// The variables that a digital channel and an analogue one can be.
    lists: [PickList; 2],
}

impl Rows {
    fn does(row: &Row) -> Vec<Does> {
        let scale = row.channel.span.is_some() && !row.channel.is_safety;
        row.suggestion.is_some().then_some(Does::Use).into_iter().chain(scale.then_some(Does::Scale)).collect()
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
            Stands::Safety | Stands::NotTried | Stands::NotChecked => (says, Tone::Neutral),
            Stands::NoName if !is_input => (says, Tone::Neutral),
            Stands::NoName | Stands::SameName(_) | Stands::Missing | Stands::DoesNotFit { .. } | Stands::Constant => (says, Tone::Warning),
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
            CHANNEL => Cell::Text(self.called.get(&key).cloned().unwrap_or_default()),
            TEXT => Cell::read(channel.text.clone().unwrap_or_default()),
            SIDE => Cell::read(if key.is_output { OUTPUTS } else { INPUTS }),
            WAY => Cell::read(if key.is_output { FROM_PLC } else { TO_PLC }),
            VARIABLE if channel.is_safety => Cell::read(channel.variable.clone().unwrap_or_default()),
            VARIABLE => Cell::Input(channel.variable.clone().unwrap_or_default()),
            TYPE => match &row.stands {
                Stands::Matched(kind) => Cell::read(kind.to_string()),
                Stands::DoesNotFit { found } => Cell::Badge(found.clone(), Tone::Error),
                Stands::Safety
                | Stands::NotTried
                | Stands::NoName
                | Stands::SameName(_)
                | Stands::NotChecked
                | Stands::Missing
                | Stands::Constant => Cell::Empty,
            },
            NOW => self.now.get(&key).map_or(Cell::Empty, |(now, _)| Cell::Text(words::value(now.value))),
            DO => {
                let word = |does: Does| match does {
                    Does::Use => tr!("simulation.line.use").to_string(),
                    Does::Scale => tr!("simulation.plc.scale").to_string(),
                };
                let all: Vec<String> = Rows::does(row).into_iter().map(word).collect();
                if all.is_empty() { Cell::Empty } else { Cell::Buttons(all) }
            }
            STANDS => {
                let (says, tone) = self.stands(key, row);
                if tone == Tone::Neutral { Cell::read(says) } else { Cell::Badge(says, tone) }
            }
            _ => Cell::Empty,
        }
    }

    fn tip(&self, key: Chan, col: ColumnId) -> Option<String> {
        let row = self.rows.get(&key)?;
        match col {
            STANDS => Some(self.stands(key, row).0),
            VARIABLE => row.channel.variable.clone(),
            TEXT => row.channel.text.clone(),
            _ => None,
        }
    }

    fn picks(&self, key: Chan, _: ColumnId) -> PickList {
        let Some(row) = self.rows.get(&key) else { return PickList::default() };
        let [digital, analogue] = &self.lists;
        let mut list = if row.channel.is_analogue() { analogue } else { digital }.clone();
        let ask = tr!("simulation.plc.pick_or_type").to_string();
        if list.items.is_empty() {
            // Nothing to pick from: the field takes the name itself.
            list.typed = Some(row.channel.variable.clone().unwrap_or_default());
        } else if row.channel.variable.is_some() {
            let none = PickItem { text: tr!("simulation.plc.no_variable").to_string(), ..PickItem::default() };
            list.items.insert(0, none);
        }
        PickList { own: Some(Own { label: tr!("simulation.plc.another_name").to_string(), ask: ask.clone() }), find: ask, ..list }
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

/// What the rows were read of: the drawing, and the names of the PLC.
type Of = (Arc<Reading>, Option<Arc<PlcNames>>);

/// The table between frames.
pub(crate) struct Names {
    rows: Rows,
    table: Table<Chan>,
    of: Option<Of>,
}

impl Default for Names {
    fn default() -> Names {
        let cols = vec![
            Column::read(CHANNEL.0, en!("simulation.plc.channel"), Width::Initial(90.0)).unsorted(),
            Column::read(TEXT.0, en!("simulation.plc.in_the_drawing"), Width::Initial(230.0)).unsorted(),
            Column::read(WAY.0, "", Width::Fixed(34.0)).unsorted(),
            Column::pick(VARIABLE.0, en!("simulation.plc.variable"), Width::Initial(340.0)).unsorted(),
            Column::read(TYPE.0, en!("cables.editor.type"), Width::Initial(90.0)).unsorted(),
            Column::read(NOW.0, en!("shell.compare.now"), Width::Initial(90.0)).unsorted(),
            Column::read(DO.0, "", Width::Initial(170.0)).unsorted(),
            Column::read(STANDS.0, "", Width::Remainder).unsorted(),
        ];
        Names {
            rows: Rows { cols, ..Rows::default() },
            table: plain_table("ecad.simulation.plc.names", "names", en!("simulation.plc.no_channels")),
            of: None,
        }
    }
}

impl Names {
    /// How many names are suggested.
    pub(super) fn suggested(&self) -> usize {
        self.rows.rows.values().filter(|row| row.suggestion.is_some()).count()
    }

    /// How many channels the PLC has a variable for, and how many can have one.
    fn matched(&self) -> [usize; 2] {
        let can = self.rows.rows.values().filter(|row| !matches!(row.stands, Stands::Safety | Stands::NotTried));
        let is_matched = |row: &&Row| matches!(row.stands, Stands::Matched(_));
        [can.clone().filter(is_matched).count(), can.count()]
    }

    fn set(&mut self, reading: &Arc<Reading>, names: Option<&Arc<PlcNames>>) {
        let is_same = |(was, of): &Of| Arc::ptr_eq(was, reading) && of.as_ref().map(Arc::as_ptr) == names.map(Arc::as_ptr);
        if self.of.as_ref().is_some_and(is_same) {
            return;
        }
        let all = reading.drawn.plc_channels();
        let called = |channel: &PlcChannel| {
            let of_circuit = || reading.drawn.rest().thing_of(&channel.id).map(|thing| reading.drawn.rest().name(thing));
            channel.address.clone().or_else(of_circuit).or_else(|| channel.text.clone()).unwrap_or_default()
        };
        let mut rows = rows(&all, names.map(Arc::as_ref));
        rows.sort_by_key(|row| row.channel.direction == Direction::FromPlc);
        let keyed: Vec<(Chan, Row)> = rows.into_iter().filter_map(|row| Some((Chan::of(&row.channel.id)?, row))).collect();
        self.rows.keys = keyed.iter().map(|(key, _)| *key).collect();
        self.rows.called = keyed.iter().map(|(key, row)| (*key, called(&row.channel))).collect();
        self.rows.rows = keyed.into_iter().collect();
        self.rows.lists = [false, true].map(|is_analogue| names.map(|names| offered(names, is_analogue)).unwrap_or_default());
        renew(&mut self.table, &self.rows);
        self.table.view.set_group(&self.rows, Some(SIDE));
        self.of = Some((reading.clone(), names.cloned()));
    }
}

/// The variables of a PLC that a channel can be, by the list each is in.
fn offered(names: &PlcNames, is_analogue: bool) -> PickList {
    let is_digital = |kind: ValueType| matches!(kind, ValueType::Bool | ValueType::Bit);
    let fits = names.list().iter().filter(|variable| {
        let fits = matches!(variable.kind, VariableKind::Usable(kind) if is_digital(kind) != is_analogue);
        fits && !variable.constant
    });
    let mut items: Vec<PickItem> = fits
        .map(|variable| {
            let group = variable.name.rsplit_once('.').map(|(group, _)| group.to_owned()).unwrap_or_default();
            PickItem { group, text: variable.name.clone(), value: variable.name.clone(), swatch: None, off: None }
        })
        .collect();
    items.sort_by(|a, b| (&a.group, &a.text).cmp(&(&b.group, &b.text)));
    PickList { items, ..PickList::default() }
}

/// The names `given` to channels as an I/O list. `None`: a slot of one is in no node, where a list can't say which it is.
fn as_list(doc: &Document, given: &[(Chan, String)]) -> Option<String> {
    let quoted = |text: &str| format!("\"{}\"", text.replace('"', "\"\""));
    let line = |(key, variable): &(Chan, String)| {
        let node::NodeRef::Node(of) = node::node_ref(doc, key.device) else { return None };
        let number = node::slots_naming(doc, of).into_iter().find(|(slot, _)| *slot == key.device)?.1?;
        let channel = key.channel.saturating_add(channels::first_number(doc, key.device));
        Some(format!("{},{number},{channel},{}\n", quoted(&ecad_electrical::devices::tags::tag_words(doc, of)), quoted(variable)))
    };
    let lines: String = given.iter().map(line).collect::<Option<_>>()?;
    let headings = [ListField::Node, ListField::Slot, ListField::Channel, ListField::PlcVariable].map(ListField::label);
    Some(format!("{}\n{lines}", headings.join(",")))
}

impl App {
    /// Manage ▸ PLC.
    pub(in crate::simulation) fn plc_part(&mut self, ui: &mut egui::Ui, reading: &Arc<Reading>) {
        let names = self.plc_names();
        let scales = self.simulation.plc.kept.scales.clone();
        let now = self.trial(|_, t| {
            let read = |now: Now| {
                let reading = t.thing_of(&now.id).and_then(|thing| t.reading(thing));
                let value = now.value.number().and(reading).map(|reading| crate::simulation::words::reading(&reading));
                Some((Chan::of(&now.id)?, (now, value)))
            };
            t.plc_now().into_iter().filter_map(read).collect::<HashMap<_, _>>()
        });
        let table = &mut self.simulation.plc.names;
        (table.rows.scales, table.rows.now) = (scales, now.unwrap_or_default());
        table.set(reading, names.as_ref());
        let room = ui.available_rect_before_wrap();
        framed(ui, room, "ecad.simulation.plc.names", |ui| self.names_table(ui, names.is_some()));
    }

    fn names_table(&mut self, ui: &mut egui::Ui, has_names: bool) {
        self.plc_head(ui, has_names);
        let mut did = None;
        let mut child =
            ui.new_child(egui::UiBuilder::new().max_rect(ui.available_rect_before_wrap().with_max_y(ui.max_rect().bottom() - size::CONTROL)));
        let table = &mut self.simulation.plc.names;
        for event in table.table.show(&mut child, &table.rows) {
            match event {
                TableEvent::Commit { key, value, .. } => did = Some((key, value)),
                TableEvent::Button { key, index, .. } => {
                    let Some(row) = table.rows.rows.get(&key) else { continue };
                    match (Rows::does(row).get(index), &row.suggestion) {
                        (Some(Does::Use), Some(suggestion)) => did = Some((key, suggestion.variable.clone())),
                        (Some(Does::Scale), _) => {
                            let kind = if let Stands::Matched(kind) = row.stands { Some(kind) } else { None };
                            let name = [table.rows.called.get(&key).cloned(), row.channel.text.clone()].into_iter().flatten();
                            let name = name.collect::<Vec<_>>().join("  ");
                            let own = table.rows.scales.iter().find(|(id, _)| *id == key.id()).map(|(_, scale)| *scale);
                            self.simulation.plc.scaling = super::scale::Scaling::new(key.id(), name, row.channel.span.clone(), kind, own);
                        }
                        (Some(Does::Use), None) | (None, _) => {}
                    }
                }
                TableEvent::Export(what) => crate::workspace::export(ui, what),
                TableEvent::Selected(_) | TableEvent::GoTo { .. } | TableEvent::Open(_) => {}
            }
        }
        if let Some((key, value)) = did {
            self.name_channel(key, &value);
        }
        let foot = egui::Rect::from_min_max(egui::pos2(ui.max_rect().left(), ui.max_rect().bottom() - size::CONTROL), ui.max_rect().max);
        ui.new_child(egui::UiBuilder::new().max_rect(foot).layout(egui::Layout::left_to_right(egui::Align::Center))).scope(|ui| {
            prim::note(ui, tr!("simulation.plc.names_how"), Tone::Neutral);
        });
    }

    /// What the names are held against, how many are matched, and the way to go on while the trial keeps the drawing as it is.
    fn plc_head(&mut self, ui: &mut egui::Ui, has_names: bool) {
        let (mut stop, mut take, mut read) = (false, false, false);
        let plc = &self.simulation.plc;
        let address = plc.kept.address().map(|address| address.to_string());
        let (says, tone) = match (&plc.status, address) {
            (Some(status), address) => {
                let tone = if status.state == LinkState::Working { Tone::Ok } else { Tone::Warning };
                (super::line::says(status, address.as_deref(), plc.kept.is_elsewhere).0, tone)
            }
            (None, _) if plc.looking.is_looking() => (tr!("simulation.plc.testing").to_string(), Tone::Neutral),
            (None, None) => (tr!("simulation.plc.no_address").to_string(), Tone::Neutral),
            (None, Some(address)) if has_names => (tr!("simulation.plc.names_of", address = address), Tone::Neutral),
            (None, Some(_)) => match plc.looking.looked.as_ref().map(|looked| &looked.found) {
                Some(Err(why)) => (words::trouble(why, plc.kept.is_elsewhere), Tone::Error),
                Some(Ok(found)) => (words::state_words(found.state), Tone::Warning),
                None => (tr!("simulation.plc.names_not_read").to_string(), Tone::Neutral),
            },
        };
        let [matched, of] = plc.names.matched();
        let suggested = plc.names.suggested();
        let is_on = self.simulation.is_on;
        let can_read = self.plc_run_enabled(PlcLinkRun::ReadNames).is_ok() && !has_names;
        ui.horizontal(|ui| {
            ui.set_min_height(size::CONTROL);
            ui.spacing_mut().item_spacing.x = space::M;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if suggested > 0 {
                    let words = tr!("simulation.plc.use_all", n = suggested);
                    let button = Button::new(&words);
                    take = ui.add(if is_on { button.disabled(tr!("simulation.plc.stop_first")) } else { button }).clicked();
                }
                if can_read {
                    read = ui.add(Button::new(tr!("simulation.plc.read_names")).kind(prim::Kind::Primary)).clicked();
                }
                if is_on {
                    stop = ui.add(Button::new(tr!("simulation.plc.stop_to_change"))).on_hover_text(tr!("simulation.plc.stop_first")).clicked();
                }
                prim::read_value(ui, &tr!("simulation.plc.matched_of", n = matched.to_string(), of = of.to_string()));
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let shown = prim::note(ui, &says, tone);
                    ecad_widgets::live::announce_new(&shown.ctx, "ecad.simulation.plc.names", &says);
                });
            });
        });
        ui.add_space(space::S);
        if stop {
            self.stop_simulation();
        }
        if take {
            self.use_suggestions();
        }
        if read {
            self.look_at_plc();
        }
    }

    /// Stores the variable of a channel. A blank one takes it away.
    fn name_channel(&mut self, key: Chan, variable: &str) {
        let given = Some(variable.trim().to_owned()).filter(|name| !name.is_empty());
        let index = Some(TextOrNumber::Number(key.channel.into()));
        let params = PlcchannelParams { slot: key.device.hex(), index, plc_variable: Some(given), ..PlcchannelParams::default() };
        if let Err(why) = self.call::<Plcchannel>(params) {
            self.simulation.plc.names.table.refuse(key, VARIABLE, why.to_string());
        }
    }

    /// Takes every name that is suggested.
    pub(super) fn use_suggestions(&mut self) {
        let rows = &self.simulation.plc.names.rows;
        let suggested = |key: &Chan| Some((*key, rows.rows.get(key)?.suggestion.as_ref()?.variable.clone()));
        let given: Vec<(Chan, String)> = rows.keys.iter().filter_map(suggested).collect();
        let list = self.read_doc(|doc| as_list(doc, &given)).flatten().filter(|_| given.len() > 1);
        let Some(text) = list else {
            for (key, variable) in given {
                self.name_channel(key, &variable);
            }
            return;
        };
        let params = ImportlistParams { text: Some(text), kind: Some(ListKind::Io), ..ImportlistParams::default() };
        let refused = match self.call::<Importlist>(params) {
            Ok(done) => done.rows.iter().flat_map(|row| &row.problems).map(|problem| problem.words.clone()).collect::<Vec<_>>().join(" "),
            Err(why) => why.to_string(),
        };
        if !refused.is_empty() {
            self.refuse(tr!("simulation.plc.link"), refused, None);
        }
    }
}
