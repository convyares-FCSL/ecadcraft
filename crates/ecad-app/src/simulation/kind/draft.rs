//! A kind as it is being filled in: its fields, which of them are guesses, and what is wrong at each.
//!
//! # Semantics
//! - It is of one function of the device. What else the device is has a draft of its own ([`super::Giving`]).
//! - The fields are those the kind takes ([`FunctionKind::takes`]), in the order a person thinks of them. A drive is asked first what gives it its
//!   speed ([`SpeedBy`]), and then only for that.
//! - A point that is not picked yet is blank, and left out of the form that is held against the drawing ([`Draft::clean`]).
//! - A field is a guess while it is as the marks of the points have it, and a person's own from the first change on.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::Word;
use ecad_model::geometry::units::Current;
use ecad_model::objects::behaviour::Springs;
use ecad_model::objects::devices::PoleKind;
use ecad_simulation::script::Wrong;
use ecad_simulation::setup::kinds::{Asks, FunctionKind, GivenKind, GivenWay, Of, PointUse, Resets, Takes, Told, WayMoves};
use ecad_text_macros::tr;

use crate::text::said;

/// One thing the form asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Field {
    Points(PointUse),
    Channels,
    Joins,
    Ways,
    Voltage,
    Gives,
    /// Its current or its power.
    Draws,
    RatedAmps,
    Curve,
    Positions,
    PositionNames,
    Rest,
    Springs,
    Timing,
    Time,
    Resets,
    Signal,
    Range,
    /// What gives a drive its speed.
    Speed,
    SpeedPercent,
    Up,
    Down,
}

/// What gives a drive its speed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SpeedBy {
    /// Nothing: it runs at its full one, as a soft starter does.
    Full,
    Signal,
    Fixed,
}

impl SpeedBy {
    pub(super) const ALL: [SpeedBy; 3] = [SpeedBy::Full, SpeedBy::Signal, SpeedBy::Fixed];

    fn of(form: &GivenKind) -> SpeedBy {
        if form.signal.is_some() || form.points.contains_key(&PointUse::SpeedSignal) {
            SpeedBy::Signal
        } else if form.speed_percent.is_some() {
            SpeedBy::Fixed
        } else {
            SpeedBy::Full
        }
    }
}

/// The fields of a drive, from the top of the form down.
const OF_DRIVE: [Field; 14] = [
    Field::Points(PointUse::Input),
    Field::Points(PointUse::Output),
    Field::Points(PointUse::Enable),
    Field::Points(PointUse::Direction),
    Field::Points(PointUse::SafeStop),
    Field::Speed,
    Field::Points(PointUse::SpeedSignal),
    Field::Signal,
    Field::SpeedPercent,
    Field::Up,
    Field::Down,
    Field::Ways,
    Field::Voltage,
    Field::Gives,
];

/// Those of every other kind.
const ORDER: [Field; 25] = [
    Field::Signal,
    Field::Range,
    Field::Points(PointUse::Supply),
    Field::Points(PointUse::Coil),
    Field::Points(PointUse::Set),
    Field::Points(PointUse::Input),
    Field::Points(PointUse::Output),
    Field::Channels,
    Field::Resets,
    Field::Points(PointUse::Reset),
    Field::Points(PointUse::Feedback),
    Field::Points(PointUse::Points),
    Field::Joins,
    Field::Positions,
    Field::PositionNames,
    Field::Rest,
    Field::Springs,
    Field::Timing,
    Field::Time,
    Field::Ways,
    Field::Voltage,
    Field::Gives,
    Field::Draws,
    Field::RatedAmps,
    Field::Curve,
];

fn order(is: FunctionKind) -> &'static [Field] {
    if is == FunctionKind::Drive { &OF_DRIVE } else { &ORDER }
}

impl Field {
    /// What of a kind it asks for. Of a current and a power the first.
    fn asks(self) -> Takes {
        match self {
            Field::Points(role) => Takes::Points(role),
            Field::Channels => Takes::Told(Told::Channels),
            Field::Joins => Takes::Told(Told::Joins),
            Field::Ways => Takes::Told(Told::Ways),
            Field::Voltage => Takes::Told(Told::Voltage),
            Field::Gives => Takes::Told(Told::Gives),
            Field::Draws => Takes::Told(Told::Amps),
            Field::RatedAmps => Takes::Told(Told::RatedAmps),
            Field::Curve => Takes::Told(Told::Curve),
            Field::Positions => Takes::Told(Told::Positions),
            Field::PositionNames => Takes::Told(Told::PositionNames),
            Field::Rest => Takes::Told(Told::Rest),
            Field::Springs => Takes::Told(Told::Springs),
            Field::Timing => Takes::Told(Told::Timing),
            Field::Time => Takes::Told(Told::TimeMs),
            Field::Resets => Takes::Told(Told::Resets),
            Field::Signal => Takes::Told(Told::Signal),
            Field::Range => Takes::Told(Told::Range),
            Field::Speed | Field::SpeedPercent => Takes::Told(Told::SpeedPercent),
            Field::Up => Takes::Told(Told::UpMs),
            Field::Down => Takes::Told(Told::DownMs),
        }
    }
}

/// Something wrong, at a field, at a row of the contacts, or with the whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Said {
    pub(super) field: Option<Field>,
    pub(super) way: Option<usize>,
    pub(super) why: String,
}

/// A form as it is being filled in.
#[derive(Debug, Clone)]
pub(super) struct Draft {
    pub(super) form: GivenKind,
    /// The fields that are as the marks of the points have them, and the same of each contact.
    pub(super) guessed: BTreeSet<Field>,
    pub(super) guessed_ways: Vec<bool>,
    /// What is typed, while it is, and where it does not read.
    pub(super) typed: BTreeMap<Field, String>,
    pub(super) unread: BTreeSet<Field>,
    /// Whether what it draws is told in watts, and whether a voltage is DC while none is typed.
    pub(super) by_watts: bool,
    pub(super) is_dc: BTreeMap<Field, bool>,
    /// Of a drive.
    pub(super) speed: SpeedBy,
    pub(super) fields: Vec<Field>,
    pub(super) wrong: Vec<Said>,
}

/// How many points `role` can have.
pub(super) fn counts(is: FunctionKind, role: PointUse) -> &'static [usize] {
    match (is, role) {
        (FunctionKind::Motor, PointUse::Points) => &[2, 3, 6],
        (FunctionKind::Load, PointUse::Points) => &[2, 3],
        (FunctionKind::Transmitter, PointUse::Points) => &[2, 3, 4],
        (FunctionKind::Drive, PointUse::Input) => &[2, 3],
        (FunctionKind::Drive, PointUse::Output) => &[3],
        (FunctionKind::Drive, PointUse::SafeStop) => &[2, 4],
        _ => &[2],
    }
}

/// How many points a contact has.
pub(super) fn ends(pole: PoleKind) -> usize {
    match pole {
        PoleKind::No | PoleKind::Nc => 2,
        PoleKind::Co => 3,
    }
}

/// How many points `role` has places for while `picked` are there.
fn places(is: FunctionKind, role: PointUse, picked: usize) -> usize {
    // A drive is fed with three phases more often than with one.
    if (is, role, picked) == (FunctionKind::Drive, PointUse::Input, 0) {
        return 3;
    }
    let counts = counts(is, role);
    counts.iter().copied().find(|n| *n >= picked).or(counts.last().copied()).unwrap_or(2)
}

fn pad(points: &mut Vec<String>, to: usize) {
    if points.len() < to {
        points.resize(to, String::new());
    }
}

fn picked(points: &[String]) -> Vec<String> {
    points.iter().map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()
}

/// The movements that a way of kind `is` can have.
pub(super) fn movements(is: FunctionKind) -> Vec<WayMoves> {
    let fits = |moves: &WayMoves| {
        let way = GivenWay { moves: *moves, ..GivenWay::contact(PoleKind::No, &["1", "2"]) };
        let probe = GivenKind { ways: vec![way], ..GivenKind::new(Of::Device("".into()), is) };
        !probe.wrong().iter().any(|w| matches!(w, Wrong::MovesNot { .. }))
    };
    WayMoves::ALL.iter().copied().filter(fits).collect()
}

/// The field that a word of a form stands for.
fn field_of(word: &str) -> Option<Field> {
    if word == "closed_in" {
        return Some(Field::Ways);
    }
    if word == Told::Watts.word() {
        return Some(Field::Draws);
    }
    let is_it = |field: &&Field| **field != Field::Speed && field.asks().word() == word;
    ORDER.iter().chain(&OF_DRIVE).find(is_it).copied()
}

impl Draft {
    /// `form` to be changed. `is_guess`: it is as the marks of the points have it.
    pub(super) fn new(form: GivenKind, is_guess: bool) -> Draft {
        let mut guessed = BTreeSet::new();
        if is_guess {
            guessed.extend(form.points.keys().map(|role| Field::Points(*role)));
            guessed.extend((!form.channels.is_empty()).then_some(Field::Channels));
        }
        let is_dc = [(Field::Voltage, form.voltage), (Field::Gives, form.gives)];
        // Not said yet: a drive is fed from the mains.
        let is_usual_dc = form.is != FunctionKind::Drive;
        let mut draft = Draft {
            guessed,
            guessed_ways: vec![is_guess; form.ways.len()],
            typed: BTreeMap::new(),
            unread: BTreeSet::new(),
            by_watts: form.watts.is_some(),
            is_dc: is_dc.into_iter().map(|(field, volts)| (field, volts.map_or(is_usual_dc, |v| v.current == Current::Dc))).collect(),
            speed: SpeedBy::of(&form),
            fields: Vec::new(),
            wrong: Vec::new(),
            form,
        };
        draft.lay_out();
        draft
    }

    /// Has a place for each thing it asks.
    pub(super) fn lay_out(&mut self) {
        let has_later = self.form.ways.iter().any(|w| w.moves == WayMoves::AfterItsTime);
        let is_asked = |field: &Field| match (self.form.is, *field) {
            // Its signal says what else it has.
            (FunctionKind::Transmitter, field) if self.form.signal.is_none() => field == Field::Signal,
            (FunctionKind::SafetyRelay, Field::Points(PointUse::Reset)) => self.form.resets != Some(Resets::ByItself),
            (FunctionKind::SafetyRelay, Field::Time) => has_later || self.form.time_ms.is_some(),
            (FunctionKind::Drive, Field::Points(PointUse::SpeedSignal) | Field::Signal) => self.speed == SpeedBy::Signal,
            (FunctionKind::Drive, Field::SpeedPercent) => self.speed == SpeedBy::Fixed,
            (_, _) => true,
        };
        let is = self.form.is;
        let table = is.takes();
        let is_taken = |field: &Field| table.must.contains(&field.asks()) || table.may.contains(&field.asks());
        self.fields = order(is).iter().copied().filter(is_taken).filter(is_asked).collect();
        for field in &self.fields {
            match field {
                Field::Points(role) => {
                    let points = self.form.points.entry(*role).or_default();
                    pad(points, places(is, *role, points.len()));
                }
                Field::Channels => {
                    self.form.channels.resize(self.form.channels.len().max(2), Vec::new());
                    self.form.channels.iter_mut().for_each(|c| pad(c, 2));
                }
                Field::Joins => {
                    self.form.joins.resize(self.form.joins.len().max(1), Vec::new());
                    self.form.joins.iter_mut().for_each(|j| pad(j, 2));
                }
                Field::Ways => self.form.ways.iter_mut().for_each(|w| pad(&mut w.points, ends(w.pole))),
                Field::Voltage
                | Field::Gives
                | Field::Draws
                | Field::RatedAmps
                | Field::Curve
                | Field::Positions
                | Field::PositionNames
                | Field::Rest
                | Field::Springs
                | Field::Timing
                | Field::Time
                | Field::Resets
                | Field::Signal
                | Field::Range
                | Field::Speed
                | Field::SpeedPercent
                | Field::Up
                | Field::Down => {}
            }
        }
        self.guessed_ways.resize(self.form.ways.len(), false);
    }

    /// The form as it is used, for `of`: without what is not filled in.
    pub(super) fn clean(&self, of: Of) -> GivenKind {
        let form = &self.form;
        let is_asked = |field: Field| self.fields.contains(&field);
        let points = form.points.iter().filter(|(role, _)| is_asked(Field::Points(**role))).map(|(role, points)| (*role, picked(points)));
        let groups = |of: &[Vec<String>]| of.iter().map(|g| picked(g)).filter(|g| !g.is_empty()).collect();
        let positions = form.positions.unwrap_or(u32::MAX);
        let way = |w: &GivenWay| GivenWay {
            points: picked(w.points.get(..ends(w.pole)).unwrap_or(&w.points)),
            closed_in: w.closed_in.iter().copied().filter(|p| *p < positions).collect(),
            ..w.clone()
        };
        GivenKind {
            of,
            points: points.filter(|(_, points)| !points.is_empty()).collect(),
            channels: groups(&form.channels),
            joins: groups(&form.joins),
            ways: form.ways.iter().map(way).collect(),
            springs: form.springs.clone().map(|springs| match springs {
                Springs::AllStay => Springs::AllStay,
                Springs::Back(back) => Springs::Back(back.into_iter().filter(|s| s.from.max(s.to) < positions).collect()),
            }),
            // Names and a rest are of the number they were said for.
            position_names: form.position_names.iter().filter(|_| u32::try_from(form.position_names.len()) == Ok(positions)).cloned().collect(),
            rest: form.rest.filter(|rest| *rest < positions),
            signal: form.signal.clone().filter(|_| is_asked(Field::Signal)),
            speed_percent: form.speed_percent.filter(|_| is_asked(Field::SpeedPercent)),
            ..form.clone()
        }
    }

    /// Says at its fields what is wrong with it: `found` on the drawing, and what a row of its contacts has by itself.
    pub(super) fn check(&mut self, of: Of, found: Vec<Wrong>) {
        let form = self.clean(of);
        let mut wrong: Vec<Said> = Vec::new();
        for (i, way) in form.ways.iter().enumerate() {
            let alone = GivenKind { ways: vec![way.clone()], positions: form.positions, ..GivenKind::new(form.of.clone(), form.is) };
            let own = alone.wrong().into_iter().find(|w| {
                matches!(w, Wrong::MovesNot { .. } | Wrong::TwiceGiven(_))
                    || matches!(w, Wrong::Unfit { word, .. } if field_of(word) == Some(Field::Ways))
            });
            wrong.extend(own.map(|why| Said { field: Some(Field::Ways), way: Some(i), why: self.says(&why, Some(Field::Ways)) }));
        }
        let has_wrong_way = !wrong.is_empty();
        for why in found {
            let field = self.place(&why);
            let said = Said { field, way: None, why: self.says(&why, field) };
            // A contact says it at its row already.
            let is_told = has_wrong_way && field == Some(Field::Ways) && !matches!(why, Wrong::NoPoint { .. });
            if !is_told && !wrong.contains(&said) {
                wrong.push(said);
            }
        }
        for field in self.unread.iter().filter(|field| self.fields.contains(field)) {
            wrong.retain(|w| w.field != Some(*field));
            let why = match field {
                Field::Range => tr!("simulation.kind.range_reads"),
                Field::SpeedPercent => tr!("simulation.kind.percent_reads"),
                _ => tr!("simulation.kind.above_none"),
            };
            wrong.push(Said { field: Some(*field), way: None, why: why.to_string() });
        }
        for (field, why) in self.speed_missing(&form) {
            if !wrong.iter().any(|w| w.field == Some(field)) {
                wrong.push(Said { field: Some(field), way: None, why: why.to_string() });
            }
        }
        self.wrong = wrong;
    }

    /// What a drive is without still that has its speed by what was picked. Left out, the form would say full speed.
    fn speed_missing(&self, form: &GivenKind) -> Vec<(Field, &'static str)> {
        let is_missing = |field: Field, is_there: bool| self.fields.contains(&field) && !is_there;
        let all = [
            (Field::Points(PointUse::SpeedSignal), !form.role(PointUse::SpeedSignal).is_empty(), tr!("simulation.kind.pick_both")),
            (Field::Signal, form.signal.is_some(), tr!("simulation.kind.pick_one")),
            (Field::SpeedPercent, form.speed_percent.is_some(), tr!("simulation.kind.percent_reads")),
        ];
        let of_drive = all.into_iter().filter(|_| form.is == FunctionKind::Drive);
        of_drive.filter(|(field, is_there, _)| is_missing(*field, *is_there)).map(|(field, _, why)| (field, why)).collect()
    }

    /// Whether one of its points is called `label`.
    pub(super) fn has_point(&self, label: &str) -> bool {
        self.fields.iter().any(|field| self.groups(*field).iter().flatten().any(|p| p == label))
    }

    /// The groups of points of a field.
    fn groups(&self, field: Field) -> Vec<Vec<String>> {
        match field {
            Field::Points(role) => vec![picked(self.form.role(role))],
            Field::Channels => self.form.channels.iter().map(|c| picked(c)).collect(),
            Field::Joins => self.form.joins.iter().map(|j| picked(j)).collect(),
            Field::Ways => self.form.ways.iter().map(|w| picked(&w.points)).collect(),
            Field::Voltage
            | Field::Gives
            | Field::Draws
            | Field::RatedAmps
            | Field::Curve
            | Field::Positions
            | Field::PositionNames
            | Field::Rest
            | Field::Springs
            | Field::Timing
            | Field::Time
            | Field::Resets
            | Field::Signal
            | Field::Range
            | Field::Speed
            | Field::SpeedPercent
            | Field::Up
            | Field::Down => Vec::new(),
        }
    }

    /// The field that `why` is about. `None`: the whole.
    fn place(&self, why: &Wrong) -> Option<Field> {
        let last = |is_it: &dyn Fn(&Vec<String>) -> bool| self.fields.iter().rev().copied().find(|f| self.groups(*f).iter().any(is_it));
        match why {
            Wrong::Missing { word, .. } | Wrong::Unfit { word, .. } => field_of(word),
            Wrong::Stray(word) => field_of(word),
            Wrong::OneOf { one, .. } => field_of(one),
            Wrong::MovesNot { .. } => Some(Field::Ways),
            // A point that one thing has twice, or a pair that two things have.
            Wrong::TwiceGiven(what) => {
                let is_twice = |g: &Vec<String>| g.iter().filter(|p| *p == what).count() > 1 || format!("[{}]", g.join(", ")) == *what;
                last(&is_twice).or_else(|| self.fields.contains(&Field::Joins).then_some(Field::Joins))
            }
            Wrong::NoPoint { point, .. } | Wrong::NotOnSymbol { point, .. } => last(&|g| g.contains(point)),
            Wrong::OfDevice { why, .. } | Wrong::InAlso { why, .. } => self.place(why),
            Wrong::NoObject(_)
            | Wrong::NoStep
            | Wrong::NoExpectation
            | Wrong::Unknown { .. }
            | Wrong::Outside { .. }
            | Wrong::Name(_)
            | Wrong::Gone(_)
            | Wrong::NoThing
            | Wrong::Twice(_)
            | Wrong::DoesNotFit(_)
            | Wrong::NotThen { .. }
            | Wrong::TakesTime(_)
            | Wrong::NoSuchSensor(_)
            | Wrong::NeverRuns(_)
            | Wrong::FollowsAlready(_)
            | Wrong::Order { .. }
            | Wrong::Supply(_)
            | Wrong::NoSymbol(_)
            | Wrong::NotMade(_)
            | Wrong::NoBreaker(_)
            | Wrong::IsSlot(_) => None,
        }
    }

    /// `why` in the words of the form, at `field`.
    fn says(&self, why: &Wrong, field: Option<Field>) -> String {
        match (why, field) {
            (Wrong::Missing { .. } | Wrong::Unfit { .. }, Some(field)) => match field {
                Field::Points(role) => match counts(self.form.is, role) {
                    [2] => tr!("simulation.kind.pick_both").to_string(),
                    several => {
                        let all: Vec<String> = several.iter().map(ToString::to_string).collect();
                        tr!("simulation.kind.pick_some", counts = all.join(", "))
                    }
                },
                Field::Channels => tr!("simulation.kind.pick_channels").to_string(),
                Field::Joins => tr!("simulation.kind.pick_joins").to_string(),
                Field::Ways => {
                    let is_position = matches!(why, Wrong::Unfit { word, .. } if *word == "closed_in");
                    if is_position {
                        tr!("simulation.kind.pick_positions").to_string()
                    } else if matches!(why, Wrong::Missing { .. }) {
                        tr!("simulation.kind.say_ways").to_string()
                    } else {
                        tr!("simulation.kind.pick_way").to_string()
                    }
                }
                Field::Positions => tr!("simulation.kind.positions_read").to_string(),
                Field::PositionNames => tr!("simulation.kind.names_read").to_string(),
                Field::Rest => tr!("simulation.kind.rest_reads").to_string(),
                Field::Springs => tr!("simulation.springs.pick").to_string(),
                Field::Voltage | Field::Gives | Field::Draws | Field::RatedAmps | Field::Time | Field::Up | Field::Down => {
                    tr!("simulation.kind.above_none").to_string()
                }
                Field::Speed | Field::SpeedPercent => tr!("simulation.kind.percent_reads").to_string(),
                Field::Curve | Field::Timing | Field::Resets | Field::Signal => tr!("simulation.kind.pick_one").to_string(),
                Field::Range => tr!("simulation.kind.range_reads").to_string(),
            },
            (Wrong::TwiceGiven(what), _) => {
                tr!("simulation.kind.twice", what = what.trim_matches(['[', ']']).replace(", ", "-"))
            }
            (Wrong::NoPoint { point, .. }, _) => tr!("simulation.kind.no_point", point = point.clone()),
            (Wrong::OfDevice { device, why }, field) => format!("{device}: {}", self.says(why, field)),
            (why, _) => said(&why.sentence()),
        }
    }

    /// What is wrong at `field`, but for the rows of the contacts.
    pub(super) fn wrong_at(&self, field: Option<Field>) -> Option<&str> {
        self.wrong.iter().find(|w| w.field == field && w.way.is_none()).map(|w| w.why.as_str())
    }

    pub(super) fn wrong_way(&self, way: usize) -> Option<&str> {
        self.wrong.iter().find(|w| w.way == Some(way)).map(|w| w.why.as_str())
    }

    /// Whether something in it is a guess still.
    pub(super) fn is_guess(&self) -> bool {
        self.guessed.iter().any(|f| self.fields.contains(f)) || self.guessed_ways.contains(&true)
    }

    /// A person changed `field`.
    pub(super) fn touched(&mut self, field: Field) {
        self.guessed.remove(&field);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_form_asks_for_all_that_its_kind_takes() {
        for is in FunctionKind::ALL {
            let table = is.takes();
            for takes in table.must.iter().chain(table.may) {
                let is_asked =
                    order(*is).iter().any(|field| field.asks() == *takes || (*field == Field::Draws && *takes == Takes::Told(Told::Watts)));
                assert!(is_asked, "{is:?}: {}", takes.word());
            }
        }
    }
}
