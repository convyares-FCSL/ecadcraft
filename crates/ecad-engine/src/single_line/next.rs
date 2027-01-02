//! What the single-line tools put down next. A session default of the project, so the tool card and what is typed at the prompt
//! set the same thing, and what is under the pointer follows it.

use ecad_electrical::single_line::commands::NewCableParams;
use ecad_electrical::single_line::{self, is_for_single_line};
use ecad_electrical::symbols::drawn::{Drawn, drawn};
use ecad_model::objects::single_line::Conductors;
use ecad_model::{CableId, Definition, DeviceId, Document};
use std::sync::Arc;

/// The device the next symbol stands for.
#[derive(Debug, Clone, PartialEq)]
pub enum DeviceChosen {
    /// A new one, with this tag; blank: the next free one.
    New(String),
    /// One of the project's; `None` until it is picked.
    Of(Option<DeviceId>),
}

/// The cable the next line stands for.
#[derive(Debug, Clone, PartialEq)]
pub enum CableChosen {
    /// A new one: its tag (blank: the next free one), its cable type and its length in metres, as typed.
    New { tag: String, cable_type: String, length: String },
    /// One of the project's; `None` until it is picked.
    Of(Option<CableId>),
    /// None: a feed with no cable, as a busbar or a link.
    Feed,
}

/// What goes down next.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    /// The symbol, as `singlelinesymbol` takes it.
    pub symbol: Option<String>,
    pub device: DeviceChosen,
    /// Quarter turns counter-clockwise.
    pub turns: u8,
    pub cable: CableChosen,
    /// The conductors picked, for a line whose cable type does not say them.
    pub conductors: Option<Conductors>,
    /// The name of the next supply, way or busbar, as typed, and so below.
    pub name: String,
    /// What the next busbar is fed with, and the current it is rated for.
    pub supply: String,
    pub rated: String,
    /// What the next way carries.
    pub power: String,
    pub current: String,
    /// The next way is a spare one.
    pub spare: bool,
}

impl Default for Choice {
    fn default() -> Choice {
        Choice {
            symbol: None,
            device: DeviceChosen::New(String::new()),
            turns: 0,
            // A cable comes into the lists only once a person says there is one.
            cable: CableChosen::Feed,
            conductors: None,
            name: String::new(),
            supply: String::new(),
            rated: String::new(),
            power: String::new(),
            current: String::new(),
            spare: false,
        }
    }
}

/// A single-line symbol to pick from.
#[derive(Debug, Clone)]
pub struct Offered {
    /// What `singlelinesymbol` takes.
    pub key: String,
    pub name: String,
    pub definition: Arc<Definition>,
}

/// The single-line symbols of the project, those of ISO that the project draws, and of the libraries this computer offers, by
/// name; one the project has is not listed twice.
pub fn offered(p: &crate::Project) -> Vec<Offered> {
    let doc = p.ledger.document();
    let own = ecad_electrical::symbols::project::project_symbols(doc).into_iter().filter(|v| is_for_single_line(v.def));
    let mut out: Vec<Offered> = own.map(|v| Offered { key: v.id.hex(), name: v.def.name.to_string(), definition: Arc::new(v.def.clone()) }).collect();
    let found = p.display.libraries.find("");
    let of_libraries = found.iter().filter(|s| is_for_single_line(&s.definition) && ecad_electrical::symbols::taken::held(doc, s.id).is_none());
    out.extend(of_libraries.map(|s| Offered { key: s.place_key(), name: s.definition.name.to_string(), definition: s.definition.clone() }));
    // One of a library is among those above.
    for s in ecad_electrical::symbols::catalogue::STARTERS.iter().filter(|s| !s.is_size()) {
        if let Ok(Drawn::Iso(d)) = drawn(doc, s)
            && is_for_single_line(d)
        {
            out.push(Offered { key: s.key.to_string(), name: s.name.to_string(), definition: Arc::new(d.clone()) });
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.key.cmp(&b.key)));
    out
}

fn said(text: &str) -> Option<String> {
    Some(text.trim()).filter(|t| !t.is_empty()).map(str::to_string)
}

impl Choice {
    /// Keep to what the project has now: a symbol, a device or a cable that is gone is forgotten, and without a symbol the first
    /// is taken.
    pub(crate) fn follow(&mut self, doc: &Document, offered: &[Offered]) {
        if !offered.iter().any(|o| Some(&o.key) == self.symbol.as_ref()) {
            self.symbol = offered.first().map(|o| o.key.clone());
        }
        if let DeviceChosen::Of(d) = &mut self.device {
            *d = d.filter(|d| doc.devices().contains_key(d));
        }
        if let CableChosen::Of(k) = &mut self.cable {
            *k = k.filter(|k| doc.cables().contains_key(k));
        }
    }

    /// A tag, a device or a cable goes with one drawing: the next asks again.
    pub(crate) fn used(&mut self) {
        match &mut self.device {
            DeviceChosen::New(tag) => tag.clear(),
            DeviceChosen::Of(d) => *d = None,
        }
        match &mut self.cable {
            CableChosen::New { tag, length, .. } => {
                tag.clear();
                length.clear();
            }
            CableChosen::Of(k) => *k = None,
            CableChosen::Feed => {}
        }
        self.name.clear();
        self.power.clear();
        self.current.clear();
    }

    /// The new cable, as the command takes it.
    pub(crate) fn new_cable(&self) -> Option<NewCableParams> {
        let CableChosen::New { tag, cable_type, length } = &self.cable else { return None };
        Some(NewCableParams {
            tag: said(tag),
            cable_type: said(cable_type),
            length: said(length).map(ecad_electrical::commands::input::TextOrNumber::Text),
        })
    }

    /// The conductors the next line's cable type says; `None`: a person picks them.
    pub fn by_type(&self, doc: &Document) -> Option<Conductors> {
        match &self.cable {
            CableChosen::New { cable_type, .. } => single_line::type_conductors(doc, &said(cable_type)?),
            CableChosen::Of(k) => single_line::cable_conductors(doc, (*k)?),
            CableChosen::Feed => None,
        }
    }

    /// The next one's name.
    pub(crate) fn name_said(&self) -> Option<String> {
        said(&self.name)
    }

    /// The next busbar's supply and rated current.
    pub(crate) fn busbar_said(&self) -> (Option<String>, Option<String>) {
        (said(&self.supply), said(&self.rated))
    }

    /// The next way's power and current.
    pub(crate) fn way_said(&self) -> (Option<String>, Option<String>) {
        (said(&self.power), said(&self.current))
    }
}
