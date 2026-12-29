//! A kind as it is being filled in: its fields, which of them are guesses, and what is wrong at each.
//!
//! # Semantics
//! - The fields are those the kind takes, asked of the kind itself ([`GivenKind::wrong`] says of a word that it does not belong there), so
//!   there is no second list of them.
//! - A point that is not picked yet is blank, and left out of the form that is held against the drawing ([`Draft::clean`]).
//! - A field is a guess while it is as the marks of the points have it, and a person's own from the first change on.

use std::collections::{BTreeMap, BTreeSet};

use ecad_electrical::circuits::simulation::model::TimerFunction;
use ecad_electrical::circuits::simulation::script::Wrong;
use ecad_electrical::circuits::simulation::setup::kinds::{GivenKind, GivenWay, KindName, Of, Resets, Role, WayMoves};
use ecad_engine::simulation::drawn::Drawn;
use ecad_model::Word;
use ecad_model::geometry::units::{Current, RatedVoltage, Volts};
use ecad_model::objects::devices::{PoleKind, TripCurve};
use ecad_model::objects::plc::AnalogSignal;
use ecad_model::objects::signal_range::SignalRange;
use ecad_text_macros::tr;

/// One thing the form asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Field {
    Points(Role),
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
    Timing,
    Time,
    Resets,
    Signal,
    Range,
}

/// All of them, from the top of the form down.
const ORDER: [Field; 22] = [
    Field::Signal,
    Field::Range,
    Field::Points(Role::Supply),
    Field::Points(Role::Coil),
    Field::Points(Role::Set),
    Field::Points(Role::Input),
    Field::Points(Role::Output),
    Field::Channels,
    Field::Resets,
    Field::Points(Role::Reset),
    Field::Points(Role::Feedback),
    Field::Points(Role::Points),
    Field::Joins,
    Field::Positions,
    Field::Timing,
    Field::Time,
    Field::Ways,
    Field::Voltage,
    Field::Gives,
    Field::Draws,
    Field::RatedAmps,
    Field::Curve,
];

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
    pub(super) fields: Vec<Field>,
    pub(super) wrong: Vec<Said>,
}

/// How many points `role` can have.
pub(super) fn counts(is: KindName, role: Role) -> &'static [usize] {
    match (is, role) {
        (KindName::Motor, Role::Points) => &[2, 3, 6],
        (KindName::Load, Role::Points) => &[2, 3],
        (KindName::Transmitter, Role::Points) => &[2, 3, 4],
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

fn pad(points: &mut Vec<String>, to: usize) {
    if points.len() < to {
        points.resize(to, String::new());
    }
}

fn picked(points: &[String]) -> Vec<String> {
    points.iter().map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()
}

/// Whether the kind of `form` takes `field`.
fn takes(form: &GivenKind, field: Field) -> bool {
    let mut probe = GivenKind { signal: form.signal.clone(), ..GivenKind::new(form.of.clone(), form.is) };
    let two = || vec!["1".to_string(), "2".to_string()];
    let volts = Some(RatedVoltage { volts: Volts(1.0), current: Current::Dc });
    let word = match field {
        Field::Points(role) => {
            probe.points.insert(role, two());
            role.word()
        }
        Field::Channels => {
            probe.channels = vec![two()];
            "channels"
        }
        Field::Joins => {
            probe.joins = vec![two()];
            "joins"
        }
        Field::Ways => {
            probe.ways = vec![GivenWay::contact(PoleKind::No, &["1", "2"])];
            "ways"
        }
        Field::Voltage => {
            probe.voltage = volts;
            "voltage"
        }
        Field::Gives => {
            probe.gives = volts;
            "gives"
        }
        Field::Draws => {
            probe.amps = Some(1.0);
            "amps"
        }
        Field::RatedAmps => {
            probe.rated_amps = Some(1.0);
            "rated_amps"
        }
        Field::Curve => {
            probe.curve = Some(TripCurve::C);
            "curve"
        }
        Field::Positions => {
            probe.positions = Some(2);
            "positions"
        }
        Field::Timing => {
            probe.timing = Some(TimerFunction::OnDelay);
            "timing"
        }
        Field::Time => {
            probe.time_ms = Some(1);
            "time_ms"
        }
        Field::Resets => {
            probe.resets = Some(Resets::ByHand);
            "resets"
        }
        Field::Signal => {
            probe.signal = AnalogSignal::LISTED.first().cloned();
            "signal"
        }
        Field::Range => {
            probe.range = Some(SignalRange::default());
            "range"
        }
    };
    !probe.wrong().contains(&Wrong::Stray(word.to_string()))
}

/// The movements that a way of kind `is` can have.
pub(super) fn movements(is: KindName) -> Vec<WayMoves> {
    let fits = |moves: &WayMoves| {
        let way = GivenWay { moves: *moves, ..GivenWay::contact(PoleKind::No, &["1", "2"]) };
        let probe = GivenKind { ways: vec![way], ..GivenKind::new(Of::Device(String::new()), is) };
        !probe.wrong().iter().any(|w| matches!(w, Wrong::MovesNot { .. }))
    };
    WayMoves::ALL.iter().copied().filter(fits).collect()
}

/// The field that a word of the form stands for.
fn field_of(word: &str) -> Option<Field> {
    if let Some(role) = Role::parse(word) {
        return Some(Field::Points(role));
    }
    Some(match word {
        "ways" | "closed_in" => Field::Ways,
        "joins" => Field::Joins,
        "channels" => Field::Channels,
        "voltage" => Field::Voltage,
        "gives" => Field::Gives,
        "amps" | "watts" => Field::Draws,
        "rated_amps" => Field::RatedAmps,
        "curve" => Field::Curve,
        "positions" => Field::Positions,
        "timing" => Field::Timing,
        "time_ms" => Field::Time,
        "resets" => Field::Resets,
        "signal" => Field::Signal,
        "range" => Field::Range,
        _ => return None,
    })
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
        let mut draft = Draft {
            guessed,
            guessed_ways: vec![is_guess; form.ways.len()],
            typed: BTreeMap::new(),
            unread: BTreeSet::new(),
            by_watts: form.watts.is_some(),
            is_dc: is_dc.into_iter().map(|(field, volts)| (field, volts.is_none_or(|v| v.current == Current::Dc))).collect(),
            fields: Vec::new(),
            wrong: Vec::new(),
            form,
        };
        draft.lay_out();
        draft
    }

    /// Has a place for each thing it asks.
    fn lay_out(&mut self) {
        let has_later = self.form.ways.iter().any(|w| w.moves == WayMoves::AfterItsTime);
        let is_asked = |field: &Field| match (self.form.is, *field) {
            // Its signal says what else it has.
            (KindName::Transmitter, field) if self.form.signal.is_none() => field == Field::Signal,
            (KindName::SafetyRelay, Field::Points(Role::Reset)) => self.form.resets != Some(Resets::ByItself),
            (KindName::SafetyRelay, Field::Time) => has_later || self.form.time_ms.is_some(),
            (_, field) => takes(&self.form, field),
        };
        self.fields = ORDER.iter().copied().filter(is_asked).collect();
        for field in &self.fields {
            match field {
                Field::Points(role) => pad(self.form.points.entry(*role).or_default(), counts(self.form.is, *role).first().copied().unwrap_or(2)),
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
                | Field::Timing
                | Field::Time
                | Field::Resets
                | Field::Signal
                | Field::Range => {}
            }
        }
        self.guessed_ways.resize(self.form.ways.len(), false);
    }

    /// The form as it is used, for `of`: without what is not filled in.
    pub(super) fn clean(&self, of: Of) -> GivenKind {
        let form = &self.form;
        let is_asked = |role: &Role| self.fields.contains(&Field::Points(*role));
        let points = form.points.iter().filter(|(role, _)| is_asked(role)).map(|(role, points)| (*role, picked(points)));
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
            ..form.clone()
        }
    }

    /// Holds it against the drawing again, after a change.
    pub(super) fn check(&mut self, drawn: &Drawn, of: Of) {
        self.lay_out();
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
        for why in drawn.wrong_in(&form) {
            let field = self.place(&why);
            let said = Said { field, way: None, why: self.says(&why, field) };
            // A contact says it at its row already.
            let is_told = has_wrong_way && field == Some(Field::Ways) && !matches!(why, Wrong::NoPoint { .. });
            if !is_told && !wrong.contains(&said) {
                wrong.push(said);
            }
        }
        for field in &self.unread {
            wrong.retain(|w| w.field != Some(*field));
            let why = if *field == Field::Range { tr!("simulation.kind.range_reads") } else { tr!("simulation.kind.above_none") };
            wrong.push(Said { field: Some(*field), way: None, why: why.to_string() });
        }
        self.wrong = wrong;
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
            | Field::Timing
            | Field::Time
            | Field::Resets
            | Field::Signal
            | Field::Range => Vec::new(),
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
            Wrong::NoPoint { point, .. } => last(&|g| g.contains(point)),
            Wrong::OfDevice { why, .. } => self.place(why),
            Wrong::NoObject(_)
            | Wrong::NoStep
            | Wrong::NoExpectation
            | Wrong::Unknown { .. }
            | Wrong::Outside { .. }
            | Wrong::Name(_)
            | Wrong::DoesNotFit(_)
            | Wrong::NotThen { .. }
            | Wrong::TakesTime(_)
            | Wrong::NoSuchSensor(_)
            | Wrong::NeverRuns(_)
            | Wrong::FollowsAlready(_)
            | Wrong::Order { .. }
            | Wrong::Supply(_)
            | Wrong::NoSymbol(_)
            | Wrong::IsSlot(_) => None,
        }
    }

    /// `why` in the words of the form, at `field`.
    fn says(&self, why: &Wrong, field: Option<Field>) -> String {
        match (why, field) {
            (Wrong::Missing { .. } | Wrong::Unfit { .. }, Some(field)) => match field {
                Field::Points(role) => match counts(self.form.is, role) {
                    [_] => tr!("simulation.kind.pick_both").to_string(),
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
                Field::Voltage | Field::Gives | Field::Draws | Field::RatedAmps | Field::Time => tr!("simulation.kind.above_none").to_string(),
                Field::Curve | Field::Timing | Field::Resets | Field::Signal => tr!("simulation.kind.pick_one").to_string(),
                Field::Range => tr!("simulation.kind.range_reads").to_string(),
            },
            (Wrong::TwiceGiven(what), _) => {
                tr!("simulation.kind.twice", what = what.trim_matches(['[', ']']).replace(", ", "-"))
            }
            (Wrong::NoPoint { point, .. }, _) => tr!("simulation.kind.no_point", point = point.clone()),
            (Wrong::OfDevice { device, why }, field) => format!("{device}: {}", self.says(why, field)),
            (why, _) => why.to_string(),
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
