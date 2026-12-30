//! What is said of a new cable as its slash is drawn: its tag, its cable type, its length and the core each wire crossed
//! takes. `cableslash` makes the cable from it ([`crate::cables::commands::draw::slash_new`]); the tool that asks for it shows
//! the cores offered ([`offered`]), what cannot be so ([`wrong`]) and the cable's texts on the page ([`texts`]) before that.
//!
//! Excludes: what the person has chosen so far (the engine's `cables::next`) and anything stored.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::styles::cable::CoreOffer;
use ecad_model::objects::wire::Colours;
use ecad_model::{Cable, Core, CoreId, CoreLabel, CorePosition, Document, Pt, StyleRef};

use crate::cables::CableField;
use crate::cables::commands::cables::{BadReason, bad_value, refuse_taken};
use crate::cables::cores::OfferSource;
use crate::cables::layout::Part;
use crate::cables::slash::{Crossing, Crossings};
use crate::error::CmdError;
use crate::numbering::commands::plural;
use crate::styles::cable;

/// What is said of a new cable; what is `None` is as ECAD gives it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Said {
    /// Its tag; else the next free one.
    pub tag: Option<String>,
    /// Its cable type, by ID or name; a name no type has makes one.
    pub cable_type: Option<String>,
    /// Its length in metres.
    pub length: Option<String>,
    /// The core each wire crossed takes, in crossing order; else the type's cores in order.
    pub cores: Option<Vec<String>>,
    /// The colours cores are given by hand, by label; the others are as their label or the type says.
    pub colours: BTreeMap<String, Colours>,
}

impl Said {
    /// Whether it says more than which cable it is.
    pub fn of_a_new_cable(&self) -> bool {
        self.cable_type.is_some() || self.length.is_some() || self.cores.is_some() || !self.colours.is_empty()
    }
}

/// A core a cable type offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    pub label: String,
    /// Its colour code, where its label or the type gives one.
    pub colour: Option<String>,
}

/// The cable type `text` names, when there is one, and the cores it offers, or those its name says when it is to be made.
fn read_type(doc: &Document, text: &str) -> (Option<StyleRef>, Option<(CoreOffer, OfferSource)>) {
    let id = cable::named(doc, text).ok();
    let offer = match &id {
        Some(id) => cable::type_offer(doc, id),
        None => crate::cables::cores::type_offer(text),
    };
    (id, offer.map(|o| (o, OfferSource::Type)))
}

/// The cores cable type `cable_type` (an ID or a name, one to be made too) offers, in core order; none where it says none.
pub fn offered(doc: &Document, cable_type: Option<&str>) -> Vec<Offered> {
    let (id, offer) = cable_type.map(|t| read_type(doc, t)).unwrap_or_default();
    let Some((offer, _)) = offer else { return Vec::new() };
    let labels = offer.labels();
    let colours =
        id.map(|id| cable::type_colours(doc, &id, &|| Some((labels.len(), cable::offer_has_earth(&offer.to_string()))))).unwrap_or_default();
    let colour = |(i, label): (usize, String)| Offered { colour: crate::cables::words::core_colour(&label, i, &colours), label };
    labels.into_iter().enumerate().map(colour).collect()
}

/// What of a [`Said`] cannot be so, each in words.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Wrong {
    pub tag: Option<String>,
    pub cable_type: Option<String>,
    pub length: Option<String>,
}

impl Wrong {
    /// The first of them.
    pub fn first(&self) -> Option<&str> {
        [&self.tag, &self.cable_type, &self.length].into_iter().find_map(|w| w.as_deref())
    }
}

/// What of `said` cannot be so for a new cable across `wires` wires.
pub fn wrong(doc: &Document, said: &Said, wires: usize) -> Wrong {
    let blank = |t: &str| t.trim().is_empty();
    let words = |r: Result<(), CmdError>| r.err().map(|e| e.to_string());
    let tag = said.tag.as_deref().map(|t| match blank(t) {
        true => Err(bad_value(CableField::Tag, t, &BadReason::Empty)),
        false => {
            ecad_model::naming::tag::enter(t, crate::defaults::print::tag_style(doc)).map_err(CmdError::from).and_then(|_| refuse_taken(doc, t, None))
        }
    });
    let cable_type = said.cable_type.as_deref().map(|t| match blank(t) {
        true => Err(CmdError::input("Type the name of the new cable type, such as H07RN-F 4G1.5.")),
        false => match offered(doc, Some(t)).len() {
            n if n > 0 && n < wires => Err(too_few(&type_name(doc, t), n, wires)),
            _ => Ok(()),
        },
    });
    let length = said.length.as_deref().filter(|t| !blank(t)).map(|t| match crate::cables::length_of(t) {
        Some(_) => Ok(()),
        None => Err(bad_value(CableField::Length, t, &BadReason::NotANumber)),
    });
    Wrong { tag: tag.and_then(words), cable_type: cable_type.and_then(words), length: length.and_then(words) }
}

/// The name of the cable type `text` names, else `text` itself.
fn type_name(doc: &Document, text: &str) -> String {
    match cable::named(doc, text) {
        Ok(id) => ecad_model::registry::styles::name(doc, &cable::CATALOGUE, &id),
        Err(_) => text.trim().to_string(),
    }
}

fn too_few(name: &str, cores: usize, wires: usize) -> CmdError {
    let (cores, crossed) = (plural(cores, "core", "cores"), plural(wires, "wire", "wires"));
    CmdError::refused(format!("{name} has {cores}; the line crosses {crossed}. Choose a cable type with at least {wires} cores."))
}

/// Places the wires `found` on the cores of the new cable `cab`: those `said` names, else the cores in order; and gives the
/// cores the colours said. The cores placed.
///
/// # Errors
/// A colour for a core it does not have. Fewer cores than wires; not one core for each wire; a core named twice, or one the cable type does not have.
pub(crate) fn place(doc: &Document, cab: &mut Cable, found: &Crossings, said: &Said) -> Result<BTreeSet<CoreId>, CmdError> {
    let wires = found.members.len();
    let has: Vec<String> = cab.cores.iter().filter_map(|c| c.label_str().map(str::to_string)).collect();
    let name = || said.cable_type.as_deref().map(|t| type_name(doc, t)).unwrap_or_default();
    if !has.is_empty() && has.len() < wires {
        return Err(too_few(&name(), has.len(), wires));
    }
    let labels: Vec<Option<String>> = match &said.cores {
        None if has.is_empty() => vec![None; wires],
        None => has.into_iter().take(wires).map(Some).collect(),
        Some(named) => {
            if named.len() != wires {
                let (cores, crossed) = (plural(named.len(), "core", "cores"), plural(wires, "wire", "wires"));
                return Err(CmdError::refused(format!("`cores` names {cores}; the line crosses {crossed}: give one core for each wire.")));
            }
            let mut taken = BTreeSet::new();
            for n in named {
                if !taken.insert(n.trim().to_uppercase()) {
                    return Err(CmdError::refused(format!("`cores` names core {} twice.", n.trim())));
                }
                if !has.is_empty() && !has.iter().any(|h| h.eq_ignore_ascii_case(n.trim())) {
                    return Err(CmdError::refused(format!("{} has no core {}: its cores are {}.", name(), n.trim(), has.join(", "))));
                }
            }
            named.iter().map(|n| Some(n.trim().to_string())).collect()
        }
    };
    let mut shows = BTreeSet::new();
    for (m, label) in found.members.iter().zip(labels) {
        let label = label.map(|l| CoreLabel::new(&l)).transpose().map_err(|e| CmdError::refused(format!("Core label: {e}")))?;
        shows.insert(match label {
            Some(_) => cable::place_core(cab, label, m.position, Some(m.route)),
            None => cab.add_core(Core::at(m.position, None).placed(m.position, Some(m.route))),
        });
    }
    for (label, colours) in &said.colours {
        match cab.cores.iter_mut().find(|c| c.label_str().is_some_and(|l| l.trim().eq_ignore_ascii_case(label.trim()))) {
            Some(core) => core.colours = Some(colours.clone()),
            None => return Err(CmdError::refused(format!("The new cable has no core {} to give a colour.", crate::cables::clip(label)))),
        }
    }
    Ok(shows)
}

/// The texts of the cable `said`, tagged `tag`, at its slash `from → to` across `members`, as they are drawn once it is made.
#[allow(clippy::too_many_arguments)]
pub fn texts(
    doc: &Document, from: Pt, to: Pt, members: &[Crossing], tag: &str, said: &Said, tol: f64, measure: &dyn Fn(&str) -> f64,
    look: &dyn ecad_model::look::Look,
) -> Vec<Part> {
    let slash = crate::cables::slash::before_it_is_made(doc, from, to, members, tol);
    let cores: BTreeMap<CorePosition, String> = members.iter().map(|m| m.position).zip(said.cores.iter().flatten().cloned()).collect();
    let kind = said.cable_type.as_deref().filter(|t| !t.trim().is_empty()).and_then(|t| match read_type(doc, t) {
        (None, _) => Some(t.trim().to_string()),
        (id, offer) => crate::cables::kind_of(doc, id, offer),
    });
    let length = said.length.as_deref().and_then(crate::cables::length_of);
    crate::cables::layout::before_it_is_made(doc, &slash, &cores, tag.to_string(), kind, length, measure, look)
}

/// The place `m` of a wire crossed, by name: its wire's number, else where it runs, else its line.
pub fn wire_words(doc: &Document, m: &Crossing) -> String {
    crate::cables::slash::bare_position_name(doc, m.position)
}
