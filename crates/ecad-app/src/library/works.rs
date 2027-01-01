//! What the symbol being drawn is in a circuit: its kind, its positions, and the contacts that close in them.
//!
//! # Semantics
//! - Positions are said once. The drawing shows the one at rest, and [`given`] makes of them what the simulation stores.
//! - The one at rest is stored as position 0, and the others follow in the order they stand in ([`stored_position`]).
//! - A switch has the positions a person gives it. A breaker, a coil and a sensor have fixed ones.
//! - A contact clicked in a position closes or opens there ([`click`]). Where there are two positions it is closed in just one of them.

use std::collections::BTreeSet;

use ecad_model::ConnectionPointDef;
use ecad_model::objects::behaviour::{Spring, Springs};
use ecad_model::objects::devices::PoleKind;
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Works {
    /// `None`: nobody has said it, and nothing is stored.
    pub is: Option<Is>,
    pub positions: Vec<Position>,
    pub rest: usize,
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
            Some(Is::Breaker) => vec![tr!("library.works.off").into(), tr!("library.works.on").into(), tr!("library.works.tripped").into()],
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

/// Position `i` as it is stored: the one at rest is 0.
pub fn stored_position(i: usize, rest: usize) -> u32 {
    let stored = match i.cmp(&rest) {
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Less => i + 1,
        std::cmp::Ordering::Greater => i,
    };
    u32::try_from(stored).unwrap_or(u32::MAX)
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
    if is == Is::Switch && shape.works.positions.len() < 2 {
        (shape.works.positions, shape.works.rest, _) = Ready::OffOn.set();
    }
    lay_out(shape, was);
}

/// Gives it a ready set of positions, and the sign of what works it.
pub fn set_ready(shape: &mut Shape, ready: Ready) {
    let was = shape.works.rest();
    let (positions, rest, worked_by) = ready.set();
    shape.works = Works { is: Some(Is::Switch), positions, rest };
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
            way.closed_in = contact.closed_in.iter().map(|p| stored_position(*p, rest)).collect();
            way.closed_in.sort_unstable();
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
        let back = positions.iter().enumerate().filter_map(|(i, p)| Some((stored_position(i, rest), stored_position(p.back?, rest))));
        let mut back: Vec<Spring> = back.map(|(from, to)| Spring { from, to }).collect();
        back.sort_unstable_by_key(|s| s.from);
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
        assert_eq!((kind.is, kind.positions), (FunctionKind::Selector, Some(3)));
        // At rest is position 0, as in the built-in selector.
        assert_eq!(kind.ways.iter().map(|w| w.closed_in.clone()).collect::<Vec<_>>(), [vec![1], vec![2]]);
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
            Some((PoleKind::Nc, vec!["21".into(), "22".into()], vec![0]))
        );
    }

    #[test]
    fn a_position_that_springs_back_is_stored_so() {
        let mut shape = selector();
        if let Some(p) = shape.works.positions.get_mut(2) {
            p.back = Some(1);
        }
        let kind = given(&shape, "hoa").unwrap().unwrap();
        assert_eq!(kind.springs, Some(Springs::Back(vec![Spring { from: 2, to: 0 }])));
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
}
