//! What the symbol being drawn is in a circuit: its kind, its positions, and the contacts that close in them.
//!
//! # Semantics
//! - Positions are said once. The drawing shows the one at rest, and [`behaviour`] makes of them what the symbol stores.
//! - They are stored in the order they stand in, with their names and with the one at rest ([`behaviour`]).
//! - A switch has the positions a person gives it. A breaker, a coil and a sensor have fixed ones.
//! - A contact clicked in a position closes or opens there ([`click`]). Where there are two positions it is closed in just one of them.

use std::collections::BTreeSet;

use ecad_model::objects::behaviour::{Behaviour, FunctionWay, Spring, Springs};
use ecad_model::objects::devices::PoleKind;
use ecad_model::objects::smart::{contact_key, contact_way};
use ecad_model::{ConnectionPointDef, Definition, DefinitionName};
use ecad_simulation::script::Wrong;
use ecad_simulation::setup::kinds::{FunctionKind, GivenKind, GivenWay, Of, PointUse, WayMoves};
use ecad_text_macros::tr;
use serde::{Deserialize, Serialize};

use crate::AppError;
use crate::library::draft::Shape;
use crate::library::smart::{self, Contact, Contacts, Role, SPACING, Stands, WorkedBy, role_at};

/// The most positions a person gives a switch here.
pub const MOST_POSITIONS: usize = 12;
/// The longest name of a position.
pub const NAME_CHARS: usize = 12;
/// The positions of a breaker.
const OFF: usize = 0;
const ON: usize = 1;
const TRIPPED: usize = 2;

/// What a symbol is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Is {
    /// Worked by hand: a button, a switch, a selector.
    Switch,
    Breaker,
    /// A coil, with the contacts it moves.
    Coil,
    Lamp,
    Motor,
    Load,
    /// Something that switches by itself.
    Sensor,
}

/// A position of a switch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Position {
    pub name: String,
    /// The one it goes back to when it is let go. `None`: it stays.
    pub back: Option<usize>,
}

/// What a person said of how it works.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Works {
    /// `None`: nobody has said it here.
    pub is: Option<Is>,
    pub positions: Vec<Position>,
    pub rest: usize,
    /// What the symbol said when it was opened, where these fields can't say it: a timer's time. It stays until a kind is picked here.
    #[serde(default)]
    pub kept: Option<Behaviour>,
}

/// A ready set of positions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ready {
    OffOn,
    OffBetween,
    Steps,
    Pressed,
}

impl Ready {
    pub const ALL: [Ready; 4] = [Ready::OffOn, Ready::OffBetween, Ready::Steps, Ready::Pressed];

    pub fn words(self) -> &'static str {
        match self {
            Ready::OffOn => "0 - 1",
            Ready::OffBetween => "1 - 0 - 2",
            Ready::Steps => "0 - 1 - 2 - 3",
            Ready::Pressed => tr!("library.works.pressed"),
        }
    }

    /// The positions, which of them is at rest, and what works it.
    fn set(self) -> (Vec<Position>, usize, WorkedBy) {
        let of = |names: &[&str]| names.iter().map(|n| Position { name: (*n).to_string(), back: None }).collect::<Vec<_>>();
        match self {
            Ready::OffOn => (of(&["0", "1"]), 0, WorkedBy::Turn),
            Ready::OffBetween => (of(&["1", "0", "2"]), 1, WorkedBy::Turn),
            Ready::Steps => (of(&["0", "1", "2", "3"]), 0, WorkedBy::Turn),
            Ready::Pressed => {
                let mut all = of(&["0", "1"]);
                if let Some(pressed) = all.last_mut() {
                    pressed.back = Some(0);
                }
                (all, 0, WorkedBy::Push)
            }
        }
    }
}

impl Works {
    /// The names of its positions.
    pub fn names(&self) -> Vec<String> {
        match self.is {
            Some(Is::Switch) if self.positions.len() > 1 => self.positions.iter().map(|p| p.name.clone()).collect(),
            Some(Is::Breaker) => vec![tr!("library.works.off").into(), tr!("library.works.on").into(), tr!("simulation.stands.tripped").into()],
            _ => vec![tr!("library.works.at_rest").into(), tr!("library.works.worked").into()],
        }
    }

    /// The position at rest.
    pub fn rest(&self) -> usize {
        if self.is == Some(Is::Switch) && self.rest < self.positions.len() { self.rest } else { 0 }
    }

    /// Whether the drawing has a scale with the positions.
    pub fn has_scale(&self) -> bool {
        self.is == Some(Is::Switch) && self.positions.len() > 2
    }
}

/// Position `i` as it is stored.
fn stored_position(i: usize) -> u32 {
    u32::try_from(i).unwrap_or(u32::MAX)
}

/// The symbol of `shape` in the position `at`, and at rest when that is `None`.
pub fn made(shape: &Shape, at: Option<usize>) -> Shape {
    let (names, rest) = (shape.works.names(), shape.works.rest());
    smart::made(shape, Stands { names: if shape.works.has_scale() { &names } else { &[] }, rest, at: at.unwrap_or(rest) })
}

/// Adds the contacts, one that is open at rest.
pub fn add_contacts(shape: &mut Shape) {
    shape.contacts = Some(Contacts { list: Vec::new(), spacing: SPACING, worked_by: WorkedBy::Nothing, at: [0.0, 0.0] });
    add_contact(shape);
}

/// Adds a contact at the end: closed in a position that none is yet, or as the last one is.
pub fn add_contact(shape: &mut Shape) {
    let (count, rest) = (shape.works.names().len(), shape.works.rest());
    let Some(contacts) = &mut shape.contacts else { return };
    if contacts.list.len() >= smart::MOST {
        return;
    }
    let worked: Vec<usize> = (0..count).filter(|p| *p != rest).collect();
    let free = worked.iter().find(|p| !contacts.list.iter().any(|c| c.closed_in.contains(p)));
    let first = if shape.works.is == Some(Is::Breaker) { Some(&ON) } else { free.or(worked.first()) };
    let closed_in = match (free, contacts.list.last()) {
        (None, Some(last)) => last.closed_in.clone(),
        _ => first.copied().into_iter().collect(),
    };
    contacts.list.push(Contact { closed_in });
}

/// Takes the last contact away, and the contacts with the only one.
pub fn remove_contact(shape: &mut Shape) {
    if let Some(contacts) = &mut shape.contacts {
        contacts.list.pop();
        if contacts.list.is_empty() {
            shape.contacts = None;
        }
    }
}

/// Opens or closes contact `i` in position `at`.
pub fn click(shape: &mut Shape, i: usize, at: usize) {
    let count = shape.works.names().len();
    let Some(contact) = shape.contacts.as_mut().and_then(|c| c.list.get_mut(i)) else { return };
    if count == 2 {
        let other = 1 - at.min(1);
        let to = if contact.closed_in.contains(&at) { other } else { at };
        contact.closed_in = BTreeSet::from([to]);
    } else if !contact.closed_in.remove(&at) {
        contact.closed_in.insert(at);
    }
}

/// Makes it of kind `is`. Its contacts stay open or closed at rest as they were.
pub fn set_is(shape: &mut Shape, is: Is) {
    if shape.works.is == Some(is) {
        return;
    }
    let was = shape.works.rest();
    shape.works.is = Some(is);
    shape.works.kept = None;
    if is == Is::Switch && shape.works.positions.len() < 2 {
        (shape.works.positions, shape.works.rest, _) = Ready::OffOn.set();
    }
    lay_out(shape, was);
}

/// Gives it a ready set of positions, and the sign of what works it.
pub fn set_ready(shape: &mut Shape, ready: Ready) {
    let was = shape.works.rest();
    let (positions, rest, worked_by) = ready.set();
    shape.works = Works { is: Some(Is::Switch), positions, rest, kept: None };
    if let Some(contacts) = &mut shape.contacts {
        contacts.worked_by = worked_by;
    }
    lay_out(shape, was);
}

/// Closes each contact in a position there is now: at rest where it was so at rest `was`, and else one after the other in the others.
fn lay_out(shape: &mut Shape, was: usize) {
    let (count, rest, is_breaker) = (shape.works.names().len(), shape.works.rest(), shape.works.is == Some(Is::Breaker));
    let worked: Vec<usize> = (0..count).filter(|p| *p != rest).collect();
    let Some(contacts) = &mut shape.contacts else { return };
    let mut next = worked.iter().cycle();
    for contact in &mut contacts.list {
        let to = match (contact.closed_in.contains(&was), is_breaker) {
            // What is closed while a breaker is off is closed when it has tripped as well.
            (true, true) => vec![OFF, TRIPPED],
            (true, false) => vec![rest],
            (false, true) => vec![ON],
            (false, false) => next.next().copied().into_iter().collect(),
        };
        contact.closed_in = to.into_iter().collect();
    }
}

/// Adds a position at the end.
pub fn add_position(shape: &mut Shape) {
    let works = &mut shape.works;
    if works.positions.len() < MOST_POSITIONS {
        let free = (0..).map(|n: usize| n.to_string()).find(|n| !works.positions.iter().any(|p| p.name == *n));
        works.positions.push(Position { name: free.unwrap_or_default(), back: None });
    }
}

/// Takes the last position away, as long as two are left and it is not the one at rest.
pub fn remove_position(shape: &mut Shape) {
    let works = &mut shape.works;
    let last = works.positions.len().saturating_sub(1);
    if works.positions.len() <= 2 || works.rest == last {
        return;
    }
    works.positions.pop();
    works.positions.iter_mut().filter(|p| p.back == Some(last)).for_each(|p| p.back = None);
    for contact in shape.contacts.iter_mut().flat_map(|c| &mut c.list) {
        contact.closed_in.remove(&last);
    }
    // Of two positions a contact is closed in one.
    if shape.works.positions.len() == 2 {
        let rest = shape.works.rest();
        for contact in shape.contacts.iter_mut().flat_map(|c| &mut c.list).filter(|c| c.closed_in.len() != 1) {
            contact.closed_in = BTreeSet::from([if contact.closed_in.contains(&rest) { rest } else { 1 - rest }]);
        }
    }
}

/// Has the switch rest in position `to`. It stays there.
pub fn set_rest(shape: &mut Shape, to: usize) {
    if let Some(position) = shape.works.positions.get_mut(to) {
        position.back = None;
        shape.works.rest = to;
    }
}

/// In words, where `contact` is closed.
pub fn closed_words(contact: &Contact, names: &[String]) -> String {
    let all: Vec<&str> = contact.closed_in.iter().filter_map(|p| names.get(*p)).map(String::as_str).collect();
    match all.split_last() {
        None => tr!("library.works.never_closed").to_string(),
        Some((last, [])) => tr!("library.works.closed_in", position = (*last).to_string()),
        Some((last, before)) => tr!("library.works.closed_in_more", positions = before.join(", "), last = (*last).to_string()),
    }
}

/// What a terminal is called in a kind: its label, and its key where it has none.
fn called(p: &ConnectionPointDef) -> String {
    p.label.as_ref().map_or_else(|| p.key.to_string(), ToString::to_string)
}

/// The terminals that are no ready-drawn contact's, and the pairs among those that repeat.
fn own_points(shape: &Shape) -> (Vec<String>, Vec<[String; 2]>) {
    let whole = Shape { contacts: None, ..shape.clone() };
    let drawn = smart::repeated(&whole, whole.repeat.as_ref().map_or(1, |r| r.count));
    let all: Vec<String> = drawn.points.iter().map(called).collect();
    let in_each = (0..shape.points.len()).filter(|i| role_at(&shape.roles.points, *i) == Some(Role::Repeats)).count();
    let repeated = match &shape.repeat {
        Some(repeat) if in_each > 0 => in_each * repeat.count.max(1),
        // Nothing repeats: two terminals are one pair.
        _ => all.len(),
    };
    let of_ways = all.get(all.len().saturating_sub(repeated)..).unwrap_or_default();
    let is_pairs = if shape.repeat.is_some() && in_each > 0 { in_each == 2 } else { all.len() == 2 };
    let pairs = of_ways.chunks_exact(2).filter_map(|p| <[String; 2]>::try_from(p.to_vec()).ok());
    (all.clone(), if is_pairs { pairs.collect() } else { Vec::new() })
}

/// What the symbol drawn as `shape` stores of what it does. `None`: it says nothing of it, and a version of a symbol does as the one before.
///
/// # Errors
/// What is wrong with it, in words.
pub fn behaviour(shape: &Shape) -> Result<Option<Behaviour>, AppError> {
    let made = made(shape, None);
    if let Some(kind) = given(shape, "")? {
        let d =
            Definition { connection_points: made.points, ..Definition::new(DefinitionName::new("-").map_err(|e| AppError::refused(e.to_string()))?) };
        let first = |wrong: Vec<Wrong>| AppError::refused(wrong.first().map(ToString::to_string).unwrap_or_default());
        return kind.to_stored(&d).map(Some).map_err(first);
    }
    let is_ready = |w: &FunctionWay| (0..smart::MOST).any(|i| w.points == [contact_key(i, false), contact_key(i, true)]);
    let mut out = shape.works.kept.clone().unwrap_or_default();
    let had = out.main.ways.iter().any(is_ready);
    if shape.contacts.is_none() && !had {
        return Ok(None);
    }
    // Its other contacts stay, as long as their terminals are there.
    let is_there = |w: &FunctionWay| w.points.iter().all(|k| made.points.iter().any(|p| p.key == *k));
    out.main.ways.retain(|w| !is_ready(w) && is_there(w));
    let rest = shape.works.rest();
    for (i, contact) in shape.contacts.iter().flat_map(|c| &c.list).enumerate() {
        let was = shape.works.kept.as_ref().and_then(|b| contact_way(&b.main, i)).cloned();
        let pole = if contact.closed_in.contains(&rest) { PoleKind::Nc } else { PoleKind::No };
        let points = vec![contact_key(i, false), contact_key(i, true)];
        let fresh = FunctionWay { pole, points, power: false, moves: WayMoves::WithDevice, closed_in: Vec::new() };
        out.main.ways.push(was.map_or(fresh, |was| FunctionWay { pole, ..was }));
    }
    Ok(Some(out))
}

/// The works and the contacts that the stored symbol `d` has, in the drawing `shape` of it. What these fields can't say is kept as it is.
pub fn read(shape: &mut Shape, d: &Behaviour, contacts: Option<ecad_model::objects::smart::Contacts>) {
    let f = &d.main;
    let back = |from: usize| f.figures.springs.as_ref().and_then(|s| s.back_from(stored_position(from))).and_then(|to| usize::try_from(to).ok());
    let is = match f.kind {
        Some(FunctionKind::Selector | FunctionKind::Button | FunctionKind::Switch) => Some(Is::Switch),
        Some(FunctionKind::Breaker) => Some(Is::Breaker),
        Some(FunctionKind::Relay) => Some(Is::Coil),
        Some(FunctionKind::Lamp) => Some(Is::Lamp),
        Some(FunctionKind::Motor) => Some(Is::Motor),
        Some(FunctionKind::Load) => Some(Is::Load),
        Some(FunctionKind::Sensor) => Some(Is::Sensor),
        _ => None,
    };
    let mut works = Works { is, ..Works::default() };
    match f.kind {
        Some(FunctionKind::Selector) => {
            let named = f.figures.position_names.iter().enumerate();
            works.positions = named.map(|(i, n)| Position { name: n.to_string(), back: back(i) }).collect();
            works.rest = usize::try_from(f.figures.rests_in()).unwrap_or_default();
        }
        Some(kind @ (FunctionKind::Button | FunctionKind::Switch)) => {
            (works.positions, works.rest, _) = if kind == FunctionKind::Button { Ready::Pressed } else { Ready::OffOn }.set();
        }
        _ => {}
    }
    let closed = |way: &FunctionWay| -> BTreeSet<usize> {
        let at_rest = way.pole == PoleKind::Nc;
        match (is, way.moves) {
            _ if !way.closed_in.is_empty() => way.closed_in.iter().filter_map(|p| usize::try_from(*p).ok()).collect(),
            (Some(Is::Breaker), WayMoves::OnTrip) => {
                if at_rest {
                    [OFF, ON].into()
                } else {
                    [TRIPPED].into()
                }
            }
            (Some(Is::Breaker), _) => {
                if at_rest {
                    [OFF, TRIPPED].into()
                } else {
                    [ON].into()
                }
            }
            _ => [usize::from(!at_rest)].into(),
        }
    };
    shape.contacts = contacts.map(|c| Contacts {
        list: (0..smart::MOST).map_while(|i| contact_way(f, i)).map(|way| Contact { closed_in: closed(way) }).collect(),
        spacing: c.spacing,
        worked_by: c.worked_by,
        at: [c.at.x, c.at.y],
    });
    shape.works = works;
    // Saved as it is it has to say the same again: where it does not, the symbol says more than there is a field for.
    if !d.is_empty() && !matches!(behaviour(shape), Ok(Some(same)) if same == *d) {
        shape.works = Works { kept: Some(d.clone()), ..Works::default() };
    }
}

/// What the simulation stores for the symbol `name` drawn as `shape`. `None` while nobody has said what it is.
///
/// # Errors
/// What is wrong with it, in words.
pub fn given(shape: &Shape, name: &str) -> Result<Option<GivenKind>, AppError> {
    let Some(is) = shape.works.is else { return Ok(None) };
    let (own, pairs) = own_points(shape);
    let (names, rest) = (shape.works.names(), shape.works.rest());
    let positions = &shape.works.positions;
    let kind = match is {
        Is::Switch if positions.len() > 2 => FunctionKind::Selector,
        Is::Switch if positions.iter().any(|p| p.back.is_some()) => FunctionKind::Button,
        Is::Switch => FunctionKind::Switch,
        Is::Breaker => FunctionKind::Breaker,
        Is::Coil => FunctionKind::Relay,
        Is::Lamp => FunctionKind::Lamp,
        Is::Motor => FunctionKind::Motor,
        Is::Load => FunctionKind::Load,
        Is::Sensor => FunctionKind::Sensor,
    };
    let mut made = GivenKind::new(Of::Symbol(name.to_string()), kind);
    let contacts = shape.contacts.as_ref().map(|c| c.list.as_slice()).unwrap_or_default();
    for (i, contact) in contacts.iter().enumerate() {
        let at_rest = contact.closed_in.contains(&rest);
        let [upper, lower] = smart::contact_labels(i, at_rest);
        let mut way = GivenWay::contact(if at_rest { PoleKind::Nc } else { PoleKind::No }, &[upper.as_str(), lower.as_str()]);
        if contact.closed_in.is_empty() || contact.closed_in.len() >= names.len() {
            return Err(AppError::refused(tr!("library.works.contact_never_moves", contact = (i + 1).to_string())));
        }
        if kind == FunctionKind::Selector {
            way.closed_in = contact.closed_in.iter().map(|p| stored_position(*p)).collect();
        }
        // One that is the same off and on moves when it trips, and only then.
        if is == Is::Breaker {
            let (off, on, tripped) = (at_rest, contact.closed_in.contains(&ON), contact.closed_in.contains(&TRIPPED));
            way.moves = if off == on { WayMoves::OnTrip } else { WayMoves::WithDevice };
            if off != on && off != tripped {
                return Err(AppError::refused(tr!("library.works.tripped_is_off", contact = (i + 1).to_string())));
            }
        }
        made.ways.push(way);
    }
    match is {
        Is::Switch | Is::Breaker | Is::Sensor => {
            let way =
                |[from, to]: &[String; 2]| GivenWay { power: is == Is::Breaker, ..GivenWay::contact(PoleKind::No, &[from.as_str(), to.as_str()]) };
            if kind != FunctionKind::Selector {
                made.ways.extend(pairs.iter().map(way));
            }
            if made.ways.is_empty() {
                return Err(AppError::refused(tr!("library.works.needs_contacts")));
            }
        }
        Is::Coil => match own.as_slice() {
            [from, to] => _ = made.points.insert(PointUse::Coil, vec![from.clone(), to.clone()]),
            _ => return Err(AppError::refused(tr!("library.works.coil_needs_two"))),
        },
        Is::Lamp | Is::Motor | Is::Load => {
            if own.len() < 2 {
                return Err(AppError::refused(tr!("library.works.load_needs_two")));
            }
            made.ways.clear();
            made.points.insert(PointUse::Points, own);
        }
    }
    if kind == FunctionKind::Selector {
        made.positions = u32::try_from(positions.len()).ok();
        made.position_names = names;
        made.rest = Some(stored_position(rest));
        let back = positions.iter().enumerate();
        let back: Vec<Spring> = back.filter_map(|(i, p)| Some(Spring { from: stored_position(i), to: stored_position(p.back?) })).collect();
        made.springs = (!back.is_empty()).then_some(Springs::Back(back));
    }
    match made.wrong().first() {
        Some(why) => Err(AppError::refused(why.to_string())),
        None => Ok(Some(made)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selector() -> Shape {
        let mut shape = Shape::default();
        add_contacts(&mut shape);
        add_contact(&mut shape);
        set_ready(&mut shape, Ready::OffBetween);
        shape
    }

    fn closed(shape: &Shape) -> Vec<Vec<usize>> {
        shape.contacts.iter().flat_map(|c| &c.list).map(|c| c.closed_in.iter().copied().collect()).collect()
    }

    #[test]
    fn a_ready_1_0_2_has_one_contact_closed_at_each_side() {
        let shape = selector();
        assert_eq!(closed(&shape), [vec![0], vec![2]]);
        let kind = given(&shape, "hoa").unwrap().unwrap();
        assert_eq!((kind.is, kind.positions, kind.rest), (FunctionKind::Selector, Some(3), Some(1)));
        assert_eq!(kind.position_names, ["1", "0", "2"], "in the order they stand in");
        assert_eq!(kind.ways.iter().map(|w| w.closed_in.clone()).collect::<Vec<_>>(), [vec![0], vec![2]]);
    }

    #[test]
    fn a_click_closes_and_opens_and_at_rest_it_changes_the_kind() {
        let mut shape = selector();
        click(&mut shape, 1, 0);
        assert_eq!(closed(&shape), [vec![0], vec![0, 2]]);
        click(&mut shape, 1, 0);
        click(&mut shape, 1, 2);
        click(&mut shape, 1, 1);
        let kind = given(&shape, "hoa").unwrap().unwrap();
        assert_eq!(
            kind.ways.get(1).map(|w| (w.pole, w.points.clone(), w.closed_in.clone())),
            Some((PoleKind::Nc, vec!["21".into(), "22".into()], vec![1]))
        );
    }

    #[test]
    fn a_position_that_springs_back_is_stored_so() {
        let mut shape = selector();
        if let Some(p) = shape.works.positions.get_mut(2) {
            p.back = Some(1);
        }
        let kind = given(&shape, "hoa").unwrap().unwrap();
        assert_eq!(kind.springs, Some(Springs::Back(vec![Spring { from: 2, to: 1 }])));
    }

    #[test]
    fn a_contact_that_never_moves_is_named() {
        let mut shape = selector();
        click(&mut shape, 0, 0);
        assert!(given(&shape, "hoa").unwrap_err().to_string().contains('1'));
    }

    #[test]
    fn two_positions_are_a_button_or_a_switch() {
        let mut shape = Shape::default();
        add_contacts(&mut shape);
        set_ready(&mut shape, Ready::Pressed);
        assert_eq!(given(&shape, "pb").unwrap().unwrap().is, FunctionKind::Button);
        click(&mut shape, 0, 1);
        assert_eq!(given(&shape, "pb").unwrap().unwrap().ways.first().map(|w| w.pole), Some(PoleKind::Nc));
        set_ready(&mut shape, Ready::OffOn);
        assert_eq!(given(&shape, "pb").unwrap().unwrap().is, FunctionKind::Switch);
    }

    #[test]
    fn a_breaker_has_contacts_that_follow_it_and_one_that_only_tells_of_a_trip() {
        let mut shape = Shape::default();
        add_contacts(&mut shape);
        add_contact(&mut shape);
        set_is(&mut shape, Is::Breaker);
        click(&mut shape, 1, ON);
        click(&mut shape, 1, TRIPPED);
        let ways = given(&shape, "q").unwrap().unwrap().ways;
        assert_eq!(
            ways.iter().map(|w| (w.pole, w.moves)).collect::<Vec<_>>(),
            [(PoleKind::No, WayMoves::WithDevice), (PoleKind::No, WayMoves::OnTrip)]
        );
    }

    #[test]
    fn the_last_position_goes_and_every_contact_stays_closed_somewhere() {
        let mut shape = selector();
        remove_position(&mut shape);
        assert_eq!(shape.works.positions.len(), 2);
        assert!(closed(&shape).iter().all(|c| c.len() == 1));
        remove_position(&mut shape);
        assert_eq!(shape.works.positions.len(), 2, "two are left");
    }

    #[test]
    fn nothing_is_stored_while_nobody_says_what_it_is() {
        let mut shape = Shape::default();
        add_contacts(&mut shape);
        assert_eq!(given(&shape, "x"), Ok(None));
    }

    /// What is stored, read into an empty drawing.
    fn again(shape: &Shape) -> Shape {
        let stored = behaviour(shape).unwrap().unwrap();
        let mut out = Shape::default();
        read(&mut out, &stored, smart::stored(shape).unwrap().contacts);
        out
    }

    #[test]
    fn what_is_stored_opens_again_as_it_was() {
        let mut switch = selector();
        click(&mut switch, 1, 0);
        switch.works.positions[0].back = Some(1);
        assert_eq!(again(&switch), switch);
        let mut breaker = Shape::default();
        add_contacts(&mut breaker);
        add_contact(&mut breaker);
        set_is(&mut breaker, Is::Breaker);
        click(&mut breaker, 1, ON);
        click(&mut breaker, 1, TRIPPED);
        assert_eq!(again(&breaker), breaker);
        let mut plain = Shape::default();
        add_contacts(&mut plain);
        assert_eq!(again(&plain).contacts, plain.contacts, "contacts are kept though nobody said what it is");
    }

    #[test]
    fn what_these_fields_cannot_say_is_kept_when_a_contact_is_added() {
        let mut shape = selector();
        let mut stored = behaviour(&shape).unwrap().unwrap();
        stored.main.kind = Some(FunctionKind::Timer);
        stored.main.figures = ecad_model::objects::behaviour::Figures { time_ms: Some(5000), ..Default::default() };
        stored.main.ways.iter_mut().for_each(|w| (w.moves, w.closed_in) = (WayMoves::AfterItsTime, Vec::new()));
        let contacts = smart::stored(&shape).unwrap().contacts;
        read(&mut shape, &stored, contacts);
        add_contact(&mut shape);
        let now = behaviour(&shape).unwrap().unwrap().main;
        assert_eq!((now.kind, now.figures.time_ms, now.ways.len()), (Some(FunctionKind::Timer), Some(5000), 3));
        assert_eq!(now.ways.first().map(|w| w.moves), Some(WayMoves::AfterItsTime));
    }
}
