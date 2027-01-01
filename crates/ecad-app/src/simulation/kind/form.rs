//! The fields of a kind: its points by what they are for, its contacts, and its figures. Each has its mark while it is a guess, and what is
//! wrong with it under it.

use ecad_model::Word;
use ecad_model::geometry::units::{Current, RatedVoltage, Volts};
use ecad_model::objects::behaviour::{Spring, Springs, TimerFunction};
use ecad_model::objects::devices::{PoleKind, TripCurve};
use ecad_model::objects::plc::AnalogSignal;
use ecad_model::objects::signal_range::SignalRange;
use ecad_simulation::setup::kinds::{FunctionKind, GivenWay, PointUse, Resets, WayMoves};
use ecad_simulation::signals::{Carries, carries};
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry, Toggle};
use ecad_widgets::prim::{self, Button, IconButton, Mark, Segmented, Tone};
use ecad_widgets::tokens::{Icon, size, space};
use eframe::egui::{self, vec2};

use super::draft::{Draft, Field, SpeedBy, counts, ends, movements};
use super::words;
use crate::simulation::panel::read_number;
use crate::simulation::words::number;

/// The columns of a contact: what it is, each of its points, whether it is a main pole, and when it moves.
const POLE_W: f32 = 132.0;
const POINT_W: f32 = 62.0;
const MAIN_W: f32 = 66.0;
const MOVES_W: f32 = 128.0;
/// The mark of a guess, with its room.
const GUESS_W: f32 = 10.0;
const NUMBER_W: f32 = 96.0;
const CHOICE_W: f32 = 190.0;
/// Before the label of a point that is not picked.
const NONE: &str = "\u{2014}";
/// The most positions a person ticks one by one.
const TICKED: u32 = 12;

/// The mark of what is guessed.
pub(super) fn guess(ui: &mut egui::Ui) {
    prim::mark(ui, Mark::Ring, ecad_widgets::SHELL.provisional, tr!("simulation.kind.a_guess")).on_hover_text(tr!("simulation.kind.a_guess"));
}

/// One column of a row, as wide as it is in every row.
fn cell<R>(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.allocate_ui_with_layout(vec2(width, size::CONTROL), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_width(width);
        add(ui)
    })
    .inner
}

/// A field for a point, one of `labels`. Whether it changed.
fn point(ui: &mut egui::Ui, value: &mut String, labels: &[String], name: &str, placeholder: &str) -> bool {
    let options: Vec<&str> = std::iter::once(NONE).chain(labels.iter().map(String::as_str)).collect();
    let mut at = labels.iter().position(|l| l == value).map_or(usize::MAX, |i| i + 1);
    // One that the device does not have is shown, so that it can be put right.
    let shown = if value.is_empty() { placeholder.to_string() } else { value.clone() };
    let changed = Select::new(&mut at, &options, name).placeholder(&shown).width(POINT_W).show(ui).changed();
    if changed {
        *value = at.checked_sub(1).and_then(|i| labels.get(i)).cloned().unwrap_or_default();
    }
    changed
}

/// What stands in a field for a point of `role` while it is not picked.
fn placeholders(is: FunctionKind, role: PointUse) -> [&'static str; 2] {
    match (is, role) {
        (FunctionKind::PowerSupply, PointUse::Output) => ["+", "\u{2212}"],
        (_, PointUse::Supply | PointUse::Coil | PointUse::Set | PointUse::SpeedSignal) => ["+", "\u{2212}"],
        (
            _,
            PointUse::Reset
            | PointUse::Input
            | PointUse::Output
            | PointUse::Feedback
            | PointUse::Points
            | PointUse::Enable
            | PointUse::Direction
            | PointUse::SafeStop,
        ) => ["", ""],
    }
}

/// Fields for a group of points, with a way to have more or fewer where `counts` has several. Whether something changed.
fn group(ui: &mut egui::Ui, points: &mut Vec<String>, labels: &[String], counts: &[usize], name: &str, placeholders: [&str; 2]) -> bool {
    let mut changed = false;
    for (i, value) in points.iter_mut().enumerate() {
        let name = format!("{name}, {}", i + 1);
        changed |= point(ui, value, labels, &name, placeholders.get(i).copied().unwrap_or_default());
    }
    let (more, fewer) = (counts.iter().find(|n| **n > points.len()), counts.iter().rev().find(|n| **n < points.len()));
    if let Some(more) = more
        && ui.add(Button::new("+").small()).on_hover_text(tr!("simulation.kind.more_points")).clicked()
    {
        points.resize(*more, String::new());
        changed = true;
    }
    if let Some(fewer) = fewer
        && ui.add(Button::new("\u{2212}").small()).on_hover_text(tr!("simulation.kind.fewer_points")).clicked()
    {
        points.truncate(*fewer);
        changed = true;
    }
    changed
}

/// A line of the form: the label, the field, its mark while it is a guess.
fn line(ui: &mut egui::Ui, label: &str, is_guess: bool, add: impl FnOnce(&mut egui::Ui) -> bool) -> bool {
    prim::property_row(ui, label, |ui| {
        let changed = add(ui);
        if is_guess {
            ui.add_space(space::XS);
            guess(ui);
        }
        changed
    })
}

fn refused(ui: &mut egui::Ui, why: Option<&str>) {
    let Some(why) = why else { return };
    ui.horizontal(|ui| {
        ui.add_space(size::LABEL_COLUMN);
        ui.add(egui::Label::new(egui::RichText::new(why).font(small(ui)).color(ecad_widgets::color(Tone::Error.text()))).wrap());
    });
}

fn small(ui: &egui::Ui) -> egui::FontId {
    ecad_widgets::fonts::font(ui.ctx(), ecad_widgets::tokens::ui_type::SMALL)
}

/// One of `all`, by its words, or none where that `can_be_none`. The one that was picked, when that changed.
fn choice<T: Copy + PartialEq>(
    ui: &mut egui::Ui, now: Option<T>, all: &[T], word: impl Fn(T) -> String, name: &str, none: Option<&str>,
) -> Option<Option<T>> {
    let words: Vec<String> = none.map(str::to_string).into_iter().chain(all.iter().map(|x| word(*x))).collect();
    let options: Vec<&str> = words.iter().map(String::as_str).collect();
    let before = usize::from(none.is_some());
    let mut at = now.and_then(|now| all.iter().position(|x| *x == now)).map_or(if none.is_some() { 0 } else { usize::MAX }, |i| i + before);
    let field = Select::new(&mut at, &options, name).placeholder(tr!("simulation.kind.pick")).width(CHOICE_W).show(ui);
    field.changed().then(|| at.checked_sub(before).and_then(|i| all.get(i)).copied())
}

impl Draft {
    /// Draws the fields. Whether something changed.
    /// `for_one`: it is for one device, and what it leaves out is as its symbol says.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, labels: &[String], for_one: bool) -> bool {
        let mut changed = false;
        for field in self.fields.clone() {
            let is_guess = self.guessed.contains(&field);
            let is_new = match field {
                Field::Ways => self.ways(ui, labels),
                Field::Channels => self.channels(ui, labels, is_guess),
                Field::Joins => self.joins(ui, labels),
                Field::Points(role) => self.points(ui, role, labels, is_guess),
                Field::Voltage => self.volts(ui, field),
                Field::Gives => self.volts(ui, field),
                Field::Draws => self.draws(ui),
                Field::RatedAmps => line(ui, words::field(self.form.is, field), false, |ui| self.number(ui, field, "A")),
                Field::Time | Field::Up | Field::Down => line(ui, words::field(self.form.is, field), false, |ui| self.number(ui, field, "ms")),
                Field::SpeedPercent => line(ui, words::field(self.form.is, field), false, |ui| self.number(ui, field, "%")),
                Field::Speed => self.speed_by(ui),
                Field::Positions => line(ui, words::field(self.form.is, field), false, |ui| self.number(ui, field, "")),
                Field::PositionNames => self.position_names(ui),
                Field::Rest => self.rest(ui),
                Field::Springs => self.springs(ui, for_one),
                Field::Curve | Field::Timing | Field::Resets | Field::Signal => self.picks(ui, field),
                Field::Range => self.range(ui),
            };
            if field != Field::Ways {
                refused(ui, self.wrong_at(Some(field)));
            }
            if is_new {
                self.touched(field);
                changed = true;
            }
        }
        changed
    }

    fn points(&mut self, ui: &mut egui::Ui, role: PointUse, labels: &[String], is_guess: bool) -> bool {
        let is = self.form.is;
        let name = words::field(is, Field::Points(role));
        let points = self.form.points.entry(role).or_default();
        line(ui, name, is_guess, |ui| group(ui, points, labels, counts(is, role), name, placeholders(is, role)))
    }

    /// The names of its positions, typed with a stroke between, as a description has them.
    fn position_names(&mut self, ui: &mut egui::Ui) -> bool {
        let name = words::field(self.form.is, Field::PositionNames);
        let now = self.form.position_names.join(" / ");
        let mut text = self.typed.get(&Field::PositionNames).cloned().unwrap_or(now);
        let wrong = self.wrong_at(Some(Field::PositionNames));
        let entry = prim::property_row(ui, name, |ui| {
            TextEntry::new(&mut text, name).placeholder(tr!("simulation.kind.not_said")).width(CHOICE_W).invalid(wrong).show(ui)
        });
        if entry.changed() {
            self.form.position_names = text.split('/').map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect();
            self.typed.insert(Field::PositionNames, text);
        }
        if entry.lost_focus() {
            self.typed.remove(&Field::PositionNames);
        }
        entry.changed()
    }

    /// The position it rests in, and is drawn in.
    fn rest(&mut self, ui: &mut egui::Ui) -> bool {
        let name = words::field(self.form.is, Field::Rest);
        let names = self.form.position_names.clone();
        let all: Vec<u32> = (0..self.form.positions.unwrap_or_default().min(TICKED)).collect();
        let word = |p: u32| usize::try_from(p).ok().and_then(|p| names.get(p)).cloned().unwrap_or_else(|| p.to_string());
        let now = self.form.rest;
        let new = prim::property_row(ui, name, |ui| choice(ui, now, &all, word, name, Some(tr!("simulation.kind.not_said"))));
        new.map(|rest| self.form.rest = rest).is_some()
    }

    /// What a switch that turns does when it is let go: as is said elsewhere, it stays, or it goes back from the positions picked here.
    fn springs(&mut self, ui: &mut egui::Ui, for_one: bool) -> bool {
        let name = words::field(self.form.is, Field::Springs);
        let not_said = if for_one { tr!("simulation.springs.as_symbol") } else { tr!("simulation.kind.not_said") };
        let options = [not_said, tr!("simulation.springs.all_stay"), tr!("simulation.springs.some")];
        let mut at = match &self.form.springs {
            None => 0,
            Some(Springs::AllStay) => 1,
            Some(Springs::Back(_)) => 2,
        };
        let mut changed = line(ui, name, false, |ui| Select::new(&mut at, &options, name).width(CHOICE_W).show(ui).changed());
        if changed {
            self.form.springs = match at {
                0 => None,
                1 => Some(Springs::AllStay),
                _ => Some(Springs::Back(Vec::new())),
            };
        }
        let positions = self.form.positions.unwrap_or_default().min(TICKED);
        let Some(Springs::Back(back)) = &mut self.form.springs else { return changed };
        for from in 0..positions {
            let label = tr!("simulation.springs.from", position = from.to_string());
            let to: Vec<u32> = (0..positions).filter(|to| *to != from).collect();
            let words: Vec<String> = to.iter().map(|to| tr!("simulation.springs.to", position = to.to_string())).collect();
            let options: Vec<&str> = std::iter::once(tr!("simulation.springs.stays")).chain(words.iter().map(String::as_str)).collect();
            let now = back.iter().find(|s| s.from == from).and_then(|s| to.iter().position(|to| *to == s.to));
            let mut at = now.map_or(0, |i| i + 1);
            if line(ui, &label, false, |ui| Select::new(&mut at, &options, &label).width(NUMBER_W).show(ui).changed()) {
                back.retain(|s| s.from != from);
                back.extend(at.checked_sub(1).and_then(|i| to.get(i)).map(|to| Spring { from, to: *to }));
                back.sort_unstable_by_key(|s| s.from);
                changed = true;
            }
        }
        changed
    }

    /// What gives a drive its speed.
    fn speed_by(&mut self, ui: &mut egui::Ui) -> bool {
        let name = words::field(self.form.is, Field::Speed);
        let names = SpeedBy::ALL.map(words::speed_by);
        let mut at = SpeedBy::ALL.iter().position(|by| *by == self.speed).unwrap_or_default();
        line(ui, name, false, |ui| Segmented::new(&mut at, &names).name(name).show(ui).response.changed()) && {
            self.speed = SpeedBy::ALL.get(at).copied().unwrap_or(self.speed);
            true
        }
    }

    fn channels(&mut self, ui: &mut egui::Ui, labels: &[String], is_guess: bool) -> bool {
        let mut changed = false;
        for (i, channel) in self.form.channels.iter_mut().enumerate() {
            let name = tr!("devices.place.channel_n", n = i + 1);
            changed |= line(ui, &name, is_guess, |ui| {
                let changed = group(ui, channel, labels, &[2], &name, ["", ""]);
                if i == 1 && channel.iter().all(String::is_empty) {
                    prim::note(ui, tr!("simulation.kind.one_channel"), Tone::Neutral);
                }
                changed
            });
        }
        changed
    }

    fn joins(&mut self, ui: &mut egui::Ui, labels: &[String]) -> bool {
        let mut changed = false;
        let count = self.form.joins.len();
        let mut off = None;
        for (i, join) in self.form.joins.iter_mut().enumerate() {
            let name = tr!("simulation.kind.group", n = i + 1);
            changed |= line(ui, &name, false, |ui| {
                let changed = group(ui, join, labels, &[2, 3, 4, 5, 6], &name, ["", ""]);
                if count > 1 && ui.add(IconButton::new(Icon::Close, tr!("simulation.kind.take_group"))).clicked() {
                    off = Some(i);
                }
                changed
            });
        }
        if let Some(i) = off {
            self.form.joins.remove(i);
            changed = true;
        }
        ui.horizontal(|ui| {
            ui.add_space(size::LABEL_COLUMN);
            if ui.add(Button::new(tr!("simulation.kind.add_group")).small()).clicked() {
                self.form.joins.push(vec![String::new(); 2]);
                changed = true;
            }
        });
        changed
    }

    /// The number of a field as it is typed. Whether it changed.
    fn number(&mut self, ui: &mut egui::Ui, field: Field, unit: &str) -> bool {
        let form = &self.form;
        let now = match field {
            Field::Voltage => form.voltage.map(|v| v.volts.0),
            Field::Gives => form.gives.map(|v| v.volts.0),
            Field::Draws => form.watts.or(form.amps),
            Field::RatedAmps => form.rated_amps,
            Field::Positions => form.positions.map(f64::from),
            Field::Time => form.time_ms.map(f64::from),
            Field::Up => form.up_ms.map(f64::from),
            Field::Down => form.down_ms.map(f64::from),
            Field::SpeedPercent => form.speed_percent,
            Field::Points(_)
            | Field::Channels
            | Field::Joins
            | Field::Ways
            | Field::Curve
            | Field::Timing
            | Field::Resets
            | Field::PositionNames
            | Field::Rest
            | Field::Springs
            | Field::Signal
            | Field::Range
            | Field::Speed => None,
        };
        let mut text = self.typed.get(&field).cloned().unwrap_or_else(|| now.map(number).unwrap_or_default());
        let name = words::field(self.form.is, field);
        let placeholder = tr!("simulation.kind.not_said");
        let is_whole = matches!(field, Field::Positions | Field::Time | Field::Up | Field::Down);
        let entry =
            TextEntry::new(&mut text, name).number(unit).placeholder(placeholder).width(NUMBER_W).invalid(self.wrong_at(Some(field))).show(ui);
        // The field ends after its unit.
        ui.add_space(space::XXL);
        let changed = entry.changed();
        if changed {
            let is_blank = text.trim().is_empty();
            let fits = |x: &f64| *x > 0.0 && (!is_whole || (x.fract() == 0.0 && *x <= f64::from(u32::MAX)));
            let read = read_number(&text).filter(fits);
            if is_blank || read.is_some() {
                self.unread.remove(&field)
            } else {
                self.unread.insert(field)
            };
            self.typed.insert(field, text);
            self.set_number(field, read);
        }
        if entry.lost_focus() && !self.unread.contains(&field) {
            self.typed.remove(&field);
        }
        changed
    }

    fn set_number(&mut self, field: Field, to: Option<f64>) {
        let is_dc = self.is_dc.get(&field).copied().unwrap_or(true);
        let volts = || to.map(|v| RatedVoltage { volts: Volts(v), current: if is_dc { Current::Dc } else { Current::Ac } });
        let whole = || to.map(|x| x as u32);
        let form = &mut self.form;
        match field {
            Field::Voltage => form.voltage = volts(),
            Field::Gives => form.gives = volts(),
            Field::Draws => (form.amps, form.watts) = if self.by_watts { (None, to) } else { (to, None) },
            Field::RatedAmps => form.rated_amps = to,
            Field::Positions => form.positions = whole(),
            Field::Time => form.time_ms = whole(),
            Field::Up => form.up_ms = whole(),
            Field::Down => form.down_ms = whole(),
            Field::SpeedPercent => form.speed_percent = to,
            Field::Points(_)
            | Field::Channels
            | Field::Joins
            | Field::Ways
            | Field::Curve
            | Field::Timing
            | Field::Resets
            | Field::PositionNames
            | Field::Rest
            | Field::Springs
            | Field::Signal
            | Field::Range
            | Field::Speed => {}
        }
    }

    fn volts(&mut self, ui: &mut egui::Ui, field: Field) -> bool {
        let name = words::field(self.form.is, field);
        line(ui, name, false, |ui| {
            let mut changed = self.number(ui, field, "V");
            let mut at = usize::from(!self.is_dc.get(&field).copied().unwrap_or(true));
            if Segmented::new(&mut at, &["DC", "AC"]).name(name).show(ui).response.changed() {
                self.is_dc.insert(field, at == 0);
                let now = if field == Field::Gives { self.form.gives } else { self.form.voltage };
                self.set_number(field, now.map(|v| v.volts.0));
                changed = true;
            }
            changed
        })
    }

    fn draws(&mut self, ui: &mut egui::Ui) -> bool {
        let name = words::field(self.form.is, Field::Draws);
        line(ui, name, false, |ui| {
            let mut changed = self.number(ui, Field::Draws, if self.by_watts { "W" } else { "A" });
            let mut at = usize::from(self.by_watts);
            if Segmented::new(&mut at, &["A", "W"]).name(name).show(ui).response.changed() {
                let now = self.form.watts.or(self.form.amps);
                self.by_watts = at == 1;
                self.set_number(Field::Draws, now);
                changed = true;
            }
            changed
        })
    }

    fn picks(&mut self, ui: &mut egui::Ui, field: Field) -> bool {
        let name = words::field(self.form.is, field);
        line(ui, name, false, |ui| match field {
            Field::Curve => {
                let new = choice(ui, self.form.curve, TripCurve::ALL, |c| c.word().to_uppercase(), name, Some(tr!("simulation.kind.not_said")));
                new.map(|curve| self.form.curve = curve).is_some()
            }
            Field::Timing => {
                let new = choice(ui, self.form.timing, TimerFunction::ALL, |t| words::timing(t).to_string(), name, None);
                new.map(|timing| self.form.timing = timing).is_some()
            }
            Field::Resets => {
                let now = self.form.resets.unwrap_or(Resets::ByHandLetGo);
                let new = choice(ui, Some(now), Resets::ALL, |r| words::resets(r).to_string(), name, None);
                new.map(|resets| self.form.resets = resets).is_some()
            }
            Field::Signal => {
                // No thermometer sets a speed.
                let fits = |s: &AnalogSignal| self.form.is != FunctionKind::Drive || matches!(carries(s), Some(Carries::Current | Carries::Voltage));
                let all: Vec<usize> = AnalogSignal::LISTED.iter().enumerate().filter(|(_, s)| fits(s)).map(|(i, _)| i).collect();
                let now = AnalogSignal::LISTED.iter().position(|s| Some(s) == self.form.signal.as_ref());
                let label = |i: usize| AnalogSignal::LISTED.get(i).map(|s| s.label().to_string()).unwrap_or_default();
                let new = choice(ui, now, &all, label, name, None);
                new.map(|i| self.form.signal = i.and_then(|i| AnalogSignal::LISTED.get(i)).cloned()).is_some()
            }
            Field::Points(_)
            | Field::Channels
            | Field::Joins
            | Field::Ways
            | Field::Voltage
            | Field::Gives
            | Field::Draws
            | Field::RatedAmps
            | Field::Positions
            | Field::PositionNames
            | Field::Rest
            | Field::Springs
            | Field::Time
            | Field::Range
            | Field::Speed
            | Field::SpeedPercent
            | Field::Up
            | Field::Down => false,
        })
    }

    fn range(&mut self, ui: &mut egui::Ui) -> bool {
        let name = words::field(self.form.is, Field::Range);
        let mut text = self.typed.get(&Field::Range).cloned().or_else(|| self.form.range.as_ref().map(SignalRange::text)).unwrap_or_default();
        line(ui, name, false, |ui| {
            let entry = TextEntry::new(&mut text, name).placeholder("0..10 bar").width(CHOICE_W).invalid(self.wrong_at(Some(Field::Range))).show(ui);
            if entry.changed() {
                let read = SignalRange::parse(&text);
                if read.is_ok() {
                    self.unread.remove(&Field::Range)
                } else {
                    self.unread.insert(Field::Range)
                };
                self.form.range = read.ok().filter(|r| !r.is_empty());
                self.typed.insert(Field::Range, text);
            }
            entry.changed()
        })
    }

    /// The contacts and the poles, a row for each.
    fn ways(&mut self, ui: &mut egui::Ui, labels: &[String]) -> bool {
        let moves = movements(self.form.is);
        let (mut changed, mut off) = (false, None);
        // The positions of a switch that turns say when a contact is closed, and nothing is so at rest.
        let is_turned = self.form.is == FunctionKind::Selector;
        let widest = self.form.ways.iter().map(|w| ends(w.pole)).max().unwrap_or(2);
        let points_w = widest as f32 * POINT_W + (widest - 1) as f32 * space::S;
        ui.add_space(space::M);
        prim::heading(ui, tr!("simulation.kind.ways"));
        if !self.form.ways.is_empty() {
            ui.horizontal(|ui| {
                let columns =
                    [(POLE_W, tr!("simulation.kind.kind")), (points_w, tr!("simulation.kind.its_points")), (MAIN_W, tr!("simulation.kind.main"))];
                ui.spacing_mut().item_spacing.x = space::S;
                let when = (moves.len() > 1).then(|| (MOVES_W, tr!("simulation.kind.moves")));
                for (width, words) in columns.into_iter().chain(when) {
                    cell(ui, width, |ui| prim::note(ui, words, Tone::Neutral));
                }
            });
        }
        for i in 0..self.form.ways.len() {
            let is_guess = self.guessed_ways.get(i).copied().unwrap_or(false);
            let Some(way) = self.form.ways.get_mut(i) else { continue };
            let is_new = ui.push_id(i, |ui| one_way(ui, i, way, labels, &moves, Row { is_guess, is_turned, widest }, &mut off)).inner;
            let is_new = is_new | self.closed_in(ui, i);
            if is_new {
                if let Some(guess) = self.guessed_ways.get_mut(i) {
                    *guess = false;
                }
                changed = true;
            }
            if let Some(why) = self.wrong_way(i) {
                prim::note(ui, why, Tone::Error);
            }
        }
        if let Some(i) = off {
            self.form.ways.remove(i);
            self.guessed_ways.remove(i);
            changed = true;
        }
        if let Some(why) = self.wrong_at(Some(Field::Ways)) {
            prim::note(ui, why, Tone::Error);
        }
        ui.add_space(space::XS);
        if ui.add(Button::new(tr!("simulation.kind.add_way")).small()).clicked() {
            self.form.ways.push(GivenWay::contact(PoleKind::No, &["", ""]));
            changed = true;
        }
        ui.add_space(space::M);
        changed
    }

    /// The positions a contact of a switch that turns is closed in.
    fn closed_in(&mut self, ui: &mut egui::Ui, way: usize) -> bool {
        let positions = self.form.positions.unwrap_or_default().min(TICKED);
        if self.form.is != FunctionKind::Selector || positions == 0 {
            return false;
        }
        let Some(way) = self.form.ways.get_mut(way) else { return false };
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = space::M;
            ui.set_min_height(size::CONTROL);
            prim::note(ui, if way.pole == PoleKind::Co { tr!("simulation.kind.over_in") } else { tr!("simulation.kind.closed_in") }, Tone::Neutral);
            for position in 0..positions {
                let mut is_in = way.closed_in.contains(&position);
                if prim::Checkbox::new(&mut is_in, &position.to_string()).show(ui).changed() {
                    way.closed_in.retain(|p| *p != position);
                    way.closed_in.extend(is_in.then_some(position));
                    way.closed_in.sort_unstable();
                    changed = true;
                }
            }
        });
        changed
    }
}

/// How the row of a contact is laid out.
#[derive(Clone, Copy)]
struct Row {
    is_guess: bool,
    is_turned: bool,
    /// How many points the contact with the most of them has.
    widest: usize,
}

/// The row of contact `i`. Whether it changed; `off` is set when it is taken off.
fn one_way(ui: &mut egui::Ui, i: usize, way: &mut GivenWay, labels: &[String], moves: &[WayMoves], row: Row, off: &mut Option<usize>) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.set_min_height(size::CONTROL);
        ui.spacing_mut().item_spacing.x = space::S;
        let n = i + 1;
        cell(ui, POLE_W, |ui| {
            let all: &[PoleKind] = if row.is_turned { &[PoleKind::No, PoleKind::Co] } else { PoleKind::ALL };
            let word = |p: PoleKind| if row.is_turned && p != PoleKind::Co { tr!("inspector.details.contact") } else { words::pole(p) };
            let words: Vec<&str> = all.iter().map(|p| word(*p)).collect();
            let mut at = all.iter().position(|p| *p == way.pole).unwrap_or_default();
            if Select::new(&mut at, &words, &tr!("simulation.kind.way", n = n)).width(POLE_W).show(ui).changed() {
                way.pole = all.get(at).copied().unwrap_or(way.pole);
                way.points.resize(ends(way.pole), String::new());
                changed = true;
            }
        });
        for place in 0..row.widest {
            cell(ui, POINT_W, |ui| {
                let Some(value) = way.points.get_mut(place) else { return };
                let of_three = [tr!("simulation.kind.common"), tr!("simulation.kind.closed_side"), tr!("simulation.kind.open_side")];
                let is_over = way.pole == PoleKind::Co;
                let name = tr!("simulation.kind.way_point", n = n, point = place + 1);
                let words = of_three.get(place).copied().unwrap_or_default();
                ui.scope(|ui| changed |= point(ui, value, labels, &name, "")).response.on_hover_text(if is_over {
                    words
                } else {
                    tr!("simulation.kind.its_points")
                });
            });
        }
        cell(ui, MAIN_W, |ui| changed |= Toggle::new(&mut way.power, &tr!("simulation.kind.way_main", n = n)).show(ui).changed());
        if moves.len() > 1 {
            cell(ui, MOVES_W, |ui| {
                let words: Vec<&str> = moves.iter().map(|m| words::moves(*m)).collect();
                let mut at = moves.iter().position(|m| *m == way.moves).unwrap_or(usize::MAX);
                if Select::new(&mut at, &words, &tr!("simulation.kind.way_moves", n = n)).width(MOVES_W).show(ui).changed() {
                    way.moves = moves.get(at).copied().unwrap_or(way.moves);
                    changed = true;
                }
            });
        }
        cell(ui, GUESS_W, |ui| {
            if row.is_guess {
                guess(ui);
            }
        });
        if ui.add(IconButton::new(Icon::Close, &tr!("simulation.kind.take_way", n = n))).clicked() {
            *off = Some(i);
        }
    });
    changed
}
