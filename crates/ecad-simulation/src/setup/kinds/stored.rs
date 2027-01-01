//! A kind as it is stored with a symbol, and the form it is given in: the same thing, with points by their keys and by their labels.

use std::collections::BTreeMap;

use ecad_model::geometry::units::{Amps, Percent, Watts};
use ecad_model::objects::behaviour::{Behaviour, Figures, Function, FunctionKey, FunctionKind, FunctionWay, PositionName, Said, WayMoves};
use ecad_model::{Definition, PointKey, Word};

use super::super::super::script::Wrong;
use super::{GivenKind, GivenWay, Of};

impl GivenKind {
    /// The form of `stored`, with each point called as `name` calls its key. `None` while its main function has no kind; a further one
    /// with none is left out.
    pub(in super::super::super) fn of_stored(of: &Of, stored: &Behaviour, name: &dyn Fn(&PointKey) -> String) -> Option<GivenKind> {
        let mut also = stored.further.values().filter_map(|f| one(of, f, name)).collect();
        let mut form = one(of, &stored.main, name)?;
        form.also.append(&mut also);
        Some(form)
    }

    /// The form of what symbol `d` says, with its points by their labels: what [`GivenKind::to_stored`] was made of.
    pub fn of_symbol(of: &Of, d: &Definition) -> Option<GivenKind> {
        let label = |key: &PointKey| {
            let point = d.connection_points.iter().find(|p| p.key == *key);
            point.and_then(|p| p.label.as_ref()).map_or_else(|| key.to_string(), |l| l.trim().to_string())
        };
        let mut stored = Behaviour::clone(&d.behaviour);
        stored.main.figures = Figures::typed_as(&d.device_type).over(&stored.main.figures);
        GivenKind::of_stored(of, &stored, &label)
    }

    /// It as symbol `d` stores it: its labels as the keys of the symbol's points.
    ///
    /// # Errors
    /// A label that no point of the symbol has, or that several have; what the form is wrong in by itself.
    pub fn to_stored(&self, d: &Definition) -> Result<Behaviour, Vec<Wrong>> {
        let mut wrong = self.wrong();
        let mut keys: BTreeMap<&str, PointKey> = BTreeMap::new();
        for label in self.functions().flat_map(GivenKind::groups).flatten().map(|l| l.trim()) {
            if keys.contains_key(label) {
                continue;
            }
            let mut has = d.connection_points.iter().filter(|p| p.label.as_deref().map(str::trim) == Some(label));
            match (has.next(), has.next()) {
                (Some(point), None) => _ = keys.insert(label, point.key.clone()),
                (first, _) => {
                    let why = Wrong::NotOnSymbol { symbol: d.name.to_string(), point: label.to_string(), is_twice: first.is_some() };
                    if !wrong.contains(&why) {
                        wrong.push(why);
                    }
                }
            }
        }
        if !wrong.is_empty() {
            return Err(wrong);
        }
        let mut out = Behaviour { main: self.as_function(&keys), ..Behaviour::default() };
        for also in &self.also {
            // Called by its kind, with a number from the second of a kind on.
            let word = also.is.word();
            let names = (1..).map(|n: u32| if n == 1 { word.to_string() } else { format!("{word}_{n}") });
            let key = names.filter_map(|name| FunctionKey::new(&name).ok()).find(|key| !out.further.contains_key(key));
            out.further.extend(key.map(|key| (key, also.as_function(&keys))));
        }
        Ok(out)
    }

    fn as_function(&self, keys: &BTreeMap<&str, PointKey>) -> Function {
        let group = |labels: &Vec<String>| labels.iter().filter_map(|l| keys.get(l.trim()).cloned()).collect::<Vec<_>>();
        let way =
            |w: &GivenWay| FunctionWay { pole: w.pole, points: group(&w.points), power: w.power, moves: w.moves, closed_in: w.closed_in.clone() };
        Function {
            kind: Some(self.is),
            points: self.points.iter().map(|(role, labels)| (*role, group(labels))).collect(),
            channels: self.channels.iter().map(group).collect(),
            joins: self.joins.iter().map(group).collect(),
            ways: self.ways.iter().map(way).collect(),
            figures: self.figures(),
        }
    }

    /// Its figures, without those of its further functions.
    pub(in super::super::super) fn figures(&self) -> Figures {
        let names: Vec<PositionName> = self.position_names.iter().filter_map(|n| PositionName::new(n.trim()).ok()).collect();
        // Names say how many there are, so a count beside them is not stored.
        let is_named = !names.is_empty() && u32::try_from(names.len()).ok() == self.positions;
        Figures {
            voltage: self.voltage,
            gives: self.gives,
            amps: self.amps.map(Amps),
            watts: self.watts.map(Watts),
            rated_amps: self.rated_amps.map(Amps),
            dial_amps: None,
            curve: self.curve,
            positions: self.positions.filter(|_| !is_named),
            position_names: if is_named { names } else { Vec::new() },
            rest: self.rest,
            springs: self.springs.clone(),
            timing: self.timing,
            time_ms: self.time_ms,
            resets: self.resets,
            signal: self.signal.clone(),
            range: self.range.clone(),
            speed_percent: self.speed_percent.map(Percent),
            up_ms: self.up_ms,
            down_ms: self.down_ms,
        }
    }
}

fn one(of: &Of, f: &Function, name: &dyn Fn(&PointKey) -> String) -> Option<GivenKind> {
    let group = |keys: &Vec<PointKey>| keys.iter().map(name).collect::<Vec<_>>();
    let way = |w: &FunctionWay| GivenWay { pole: w.pole, points: group(&w.points), power: w.power, moves: w.moves, closed_in: w.closed_in.clone() };
    let n = &f.figures;
    Some(GivenKind {
        of: of.clone(),
        is: f.kind?,
        points: f.points.iter().map(|(role, keys)| (*role, group(keys))).collect(),
        channels: f.channels.iter().map(group).collect(),
        joins: f.joins.iter().map(group).collect(),
        ways: f.ways.iter().map(way).collect(),
        voltage: n.voltage,
        gives: n.gives,
        amps: n.amps.map(|a| a.0),
        watts: n.watts.map(|w| w.0),
        // What it is set to is what it trips at.
        rated_amps: n.dial_amps.or(n.rated_amps).map(|a| a.0),
        curve: n.curve,
        positions: n.count_positions(),
        position_names: n.position_names.iter().map(ToString::to_string).collect(),
        rest: n.rest,
        springs: n.springs.clone(),
        timing: n.timing,
        time_ms: n.time_ms,
        resets: n.resets,
        signal: n.signal.clone(),
        range: n.range.clone(),
        speed_percent: n.speed_percent.map(|p| p.0),
        up_ms: n.up_ms,
        down_ms: n.down_ms,
        also: Vec::new(),
    })
}

/// What a symbol says, with what a device and its part say over it. Contacts of the symbol were said to move as its own kind has them:
/// where another kind is said, they move as that one's do.
pub(crate) fn said_over(symbol: &Behaviour, said: &Said) -> Behaviour {
    let mut whole = symbol.with(said);
    let as_its_kind = |f: &mut Function, under: Option<FunctionKind>| {
        if let Some(is) = f.kind.filter(|is| under.is_some_and(|under| under != *is)) {
            let (poles, contacts) = usual_moves(is);
            f.ways.iter_mut().for_each(|w| w.moves = if w.power { poles } else { contacts });
        }
    };
    as_its_kind(&mut whole.main, symbol.main.kind);
    whole.further.iter_mut().for_each(|(key, f)| as_its_kind(f, symbol.further.get(key).and_then(|under| under.kind)));
    whole
}

/// When the poles and the contacts of a device that is `is` move, where nothing says it.
pub(crate) fn usual_moves(is: FunctionKind) -> (WayMoves, WayMoves) {
    match is {
        FunctionKind::OverloadRelay => (WayMoves::Never, WayMoves::OnTrip),
        FunctionKind::Timer => (WayMoves::WithDevice, WayMoves::AfterItsTime),
        FunctionKind::Passthrough
        | FunctionKind::Disconnect
        | FunctionKind::Breaker
        | FunctionKind::Fuse
        | FunctionKind::ResidualCurrentDevice
        | FunctionKind::Button
        | FunctionKind::Switch
        | FunctionKind::Selector
        | FunctionKind::Sensor
        | FunctionKind::SwitchedSensor
        | FunctionKind::Transmitter
        | FunctionKind::Relay
        | FunctionKind::LatchingRelay
        | FunctionKind::PulseRelay
        | FunctionKind::SafetyRelay
        | FunctionKind::PowerSupply
        | FunctionKind::Lamp
        | FunctionKind::Motor
        | FunctionKind::Load
        | FunctionKind::Drive
        | FunctionKind::ShuntRelease
        | FunctionKind::UndervoltageRelease => (WayMoves::WithDevice, WayMoves::WithDevice),
    }
}
