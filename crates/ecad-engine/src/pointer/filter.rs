//! The selection filter: which kinds of object a click or a selection window takes. What is left out stays drawn, and a
//! click goes through it to what lies beneath.

use std::collections::HashSet;

use ecad_canvas::doc::{Entity, Handle};
use ecad_model::{Document, Subject};

use crate::panel::draw::PanelObject;
use crate::project::{HandleMap, Mapped, Project};

/// A kind of object, as the filter names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Symbols,
    Wires,
    /// Notes, tags, wire numbers and references.
    Texts,
    /// Lines, boxes, images, and what a panel is made of.
    Shapes,
    Cables,
}

impl Class {
    pub const ALL: [Class; 5] = [Class::Symbols, Class::Wires, Class::Texts, Class::Shapes, Class::Cables];
}

/// The kinds left out; none at first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Filter {
    left_out: [bool; Class::ALL.len()],
}

impl Filter {
    pub fn takes(self, c: Class) -> bool {
        Class::ALL.iter().zip(self.left_out).any(|(x, out)| *x == c && !out)
    }

    pub fn set(&mut self, c: Class, takes: bool) {
        for (x, out) in Class::ALL.iter().zip(&mut self.left_out) {
            if *x == c {
                *out = !takes;
            }
        }
    }

    /// Whether anything is left out.
    pub fn is_on(self) -> bool {
        self.left_out.contains(&true)
    }

    /// The kinds taken.
    pub fn taken(self) -> impl Iterator<Item = Class> {
        Class::ALL.into_iter().filter(move |c| self.takes(*c))
    }
}

/// The kind of something on a single-line page: a line is picked with the cables, which it stands for.
fn single_line(s: &ecad_model::SingleLine) -> Class {
    match s {
        ecad_model::SingleLine::Symbol(_) | ecad_model::SingleLine::Supply(_) | ecad_model::SingleLine::Way(_) => Class::Symbols,
        ecad_model::SingleLine::Line(_) => Class::Cables,
        ecad_model::SingleLine::Busbar(_) => Class::Shapes,
    }
}

/// The kind of `e` on a page mapped by `map`; `None` for the sheet's frame.
fn class(doc: &Document, map: &HandleMap, e: &Entity) -> Option<Class> {
    let geometry = || if e.kind.text().is_some() { Class::Texts } else { Class::Shapes };
    Some(match map.get(e.handle) {
        None => geometry(),
        Some(Mapped::Frame(_)) => return None,
        Some(Mapped::Item(i)) => match doc.representation_of_item(i) {
            None => geometry(),
            Some((_, r)) => match r.subject {
                Subject::Device(_) => Class::Symbols,
                Subject::Wire(_) | Subject::Route(_) => Class::Wires,
                Subject::Cable(_) => Class::Cables,
                Subject::Aid(a) if ecad_electrical::continuations::continuation(doc, a).is_some() => Class::Symbols,
                Subject::Aid(a) if ecad_electrical::plc::drawn_overview::node_shown(doc, a).is_some() => Class::Symbols,
                Subject::Aid(a) => match ecad_electrical::single_line::of_aid(doc, a) {
                    Some(s) => single_line(s),
                    None => geometry(),
                },
            },
        },
        Some(Mapped::DeviceReference(r))
            if ecad_electrical::plc::draw::is_frame_rep(doc, r) || ecad_electrical::plc::drawn_overview::is_overview(doc, r) =>
        {
            Class::Symbols
        }
        Some(Mapped::DeviceReference(r)) if let Some((_, s)) = ecad_electrical::single_line::of_rep(doc, r) => single_line(s),
        Some(Mapped::Marker(..) | Mapped::SymbolLink(..) | Mapped::Panel(PanelObject::Footprint(_))) => Class::Symbols,
        Some(Mapped::Tee(_) | Mapped::JumperBar(..)) => Class::Wires,
        Some(Mapped::Fan(_) | Mapped::RefText(_)) => Class::Cables,
        Some(Mapped::Tag(_) | Mapped::Label(_) | Mapped::DeviceReference(_) | Mapped::EndName(_) | Mapped::WireOrder(_)) => Class::Texts,
        Some(Mapped::Panel(PanelObject::Label(_))) => Class::Texts,
        Some(Mapped::Panel(_) | Mapped::Image(_)) => Class::Shapes,
    })
}

/// The objects drawn on the page of drawing `uid` that `filter` leaves out.
pub fn left_out<'a>(p: &Project, uid: u64, filter: Filter, drawn: impl IntoIterator<Item = &'a Entity>) -> HashSet<Handle> {
    let Some(map) = p.page_of(uid).and_then(|page| p.pages.get(&page)).map(|v| &v.map) else { return HashSet::new() };
    let doc = p.ledger.document();
    drawn.into_iter().filter(|e| class(doc, map, e).is_some_and(|c| !filter.takes(c))).map(|e| e.handle).collect()
}
