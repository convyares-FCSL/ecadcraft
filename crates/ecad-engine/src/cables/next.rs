//! What Cable Slash asks of a new cable once its line is drawn: its tag, its cable type, its length and which wire each core
//! takes.
//!
//! The choice is a session default of the project. The running tool shows it on the page and takes it at Enter, and the
//! window's card changes it. An agent's `cableslash` says everything itself and never reads it.

use ecad_electrical::cables::asked::{self, Offered, Said, Wrong};
use ecad_model::objects::wire::Colours;
use ecad_model::{Document, StyleRef};
use std::collections::BTreeMap;

/// The cable type chosen.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum TypeChosen {
    #[default]
    None,
    /// One of the project's.
    Of(StyleRef),
    /// One to be made, by the name typed.
    New(String),
}

/// A row of the cores' table.
#[derive(Debug, Clone, PartialEq)]
pub struct CoreRow {
    /// The core; `None` where the cable type has none for the wire, or no type is chosen.
    pub core: Option<Offered>,
    /// The wire it takes, by its place among those crossed; `None`: it is spare.
    pub wire: Option<usize>,
}

/// What is asked, and what is chosen so far.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Choice {
    /// Whether the tool asks at all: the person's own setting. Without it a cable is drawn with the next tag.
    pub ask: bool,
    /// The tag; ECAD's own until another is typed.
    pub tag: String,
    /// The tag ECAD chose.
    next: String,
    cable_type: TypeChosen,
    /// Its length in metres, as typed.
    pub length: String,
    /// The wires crossed, by name, in crossing order.
    pub wires: Vec<String>,
    /// The place in the type's list of the core each wire takes.
    cores: Vec<usize>,
    /// The colours given to cores by hand, by the core's place in the type's list.
    colours: BTreeMap<usize, Colours>,
    /// Why the cable was not made, where no box shows it.
    pub refused: Option<String>,
}

impl Choice {
    /// Ask about a cable across `wires`, tagged `next` unless another tag is typed; the cores in order.
    pub(crate) fn begin(&mut self, next: String, wires: Vec<String>) {
        *self = Choice { ask: self.ask, tag: next.clone(), next, cores: (0..wires.len()).collect(), wires, ..Choice::default() };
    }

    pub fn cable_type(&self) -> &TypeChosen {
        &self.cable_type
    }

    /// Take cable type `t`; the cores are in order again, in the type's colours.
    pub fn choose_type(&mut self, t: TypeChosen) {
        if self.cable_type != t {
            self.cable_type = t;
            self.cores = (0..self.wires.len()).collect();
            self.colours.clear();
        }
    }

    /// Core `core` has these colours; `None`: those its label or the cable type says.
    pub fn colour(&mut self, core: usize, colours: Option<Colours>) {
        match colours {
            Some(c) => self.colours.insert(core, c),
            None => self.colours.remove(&core),
        };
    }

    /// Whether core `core` has a colour by hand.
    pub fn has_colour(&self, core: usize) -> bool {
        self.colours.contains_key(&core)
    }

    /// Wire `wire` takes core `core`; the wire that had it takes the core this one had.
    pub fn give(&mut self, core: usize, wire: usize) {
        let Some(had) = self.cores.get(wire).copied() else { return };
        for (i, c) in self.cores.iter_mut().enumerate() {
            if i == wire {
                *c = core;
            } else if *c == core {
                *c = had;
            }
        }
    }

    fn type_text(&self) -> Option<String> {
        match &self.cable_type {
            TypeChosen::None => None,
            TypeChosen::Of(id) => Some(id.text()),
            TypeChosen::New(name) => Some(name.clone()),
        }
    }

    /// The cores and the wire each takes: every core of the type, then the wires left without one.
    pub fn rows(&self, doc: &Document) -> Vec<CoreRow> {
        let offered = asked::offered(doc, self.type_text().as_deref());
        let wire_of = |core: usize| self.cores.iter().position(|c| *c == core);
        let n = offered.len();
        let coloured = |i: usize, c: Offered| Offered { colour: self.colours.get(&i).map(ToString::to_string).or(c.colour), ..c };
        let mut rows: Vec<CoreRow> = offered.into_iter().enumerate().map(|(i, c)| CoreRow { core: Some(coloured(i, c)), wire: wire_of(i) }).collect();
        rows.extend(self.cores.iter().enumerate().filter(|(_, c)| **c >= n).map(|(w, _)| CoreRow { core: None, wire: Some(w) }));
        rows
    }

    /// The answers, as the command takes them.
    pub(crate) fn said(&self, doc: &Document) -> Said {
        let offered = asked::offered(doc, self.type_text().as_deref());
        let labels: Option<Vec<String>> = self.cores.iter().map(|c| offered.get(*c).map(|o| o.label.clone())).collect();
        Said {
            tag: (self.tag != self.next).then(|| self.tag.trim().to_string()),
            cable_type: self.type_text(),
            length: Some(self.length.trim().to_string()).filter(|l| !l.is_empty()),
            cores: labels,
            colours: self.colours.iter().filter_map(|(i, c)| Some((offered.get(*i)?.label.clone(), c.clone()))).collect(),
        }
    }

    /// What of the answers cannot be so.
    pub fn wrong(&self, doc: &Document) -> Wrong {
        asked::wrong(doc, &self.said(doc), self.wires.len())
    }
}
