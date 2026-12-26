//! What the wires and cables of the drawing buy.
//!
//! # Semantics
//! - A **wire** is bought by the part number of the wire type of its size and colour ([`WireDraws::bought_as`]), in metres. When its own type
//!   names a part and no type is of the wire's size and colour, it is listed by its size and colour with no part. Its metres: the length typed on it, else the type's allowance,
//!   which is an estimate and is said to be one. A wire with neither is counted, never guessed.
//! - A **cable** is bought as it is supplied: a premade one by the piece, one cut from a reel by the metre of its typed
//!   length. A cable with no length is counted beside the metres, never guessed.
//! - Each is on the BOM when its own tick says so (a cable's), else its type's, else the BOM's setup.

use ecad_model::CableId;
use ecad_model::Document;
use ecad_model::objects::bom::PackSizes;
use ecad_model::objects::parts::OnBom;
use ecad_model::objects::styles::cable::Supplied;
use ecad_model::registry::Value;

use super::bom::Setup;
use super::{Qty, clean};
use crate::checks::Sentence;
use crate::defaults::bom::{CablesOnBom, WiresOnBom};
use crate::styles::wire::{WireDraw, WireDraws};

/// What a BOM row of the Wires and cables is of.
#[derive(Debug, Clone, PartialEq)]
pub enum Supply {
    /// Wire of one size and colour, as stored.
    Wire { size: Option<String>, colour: Option<String> },
    /// Cables of one part; with no part number, the one cable.
    Cable(CableId),
}

/// What a wire buys, when its wire type has a part number.
#[derive(Debug, Clone, PartialEq)]
pub struct WirePart {
    /// None when the type's part is of another size or colour than the wire.
    pub manufacturer_part_no: Option<String>,
    pub manufacturer: Option<String>,
    pub description: Option<String>,
    pub datasheet: Option<String>,
    pub link: Option<String>,
    /// Metres each of its wires is taken to need when it has no length; 0 when none is set.
    pub allowance: f64,
    /// The lengths its reels are sold in, in metres.
    pub pack_size: PackSizes,
    /// Whether its wires are listed, when the type says.
    pub on_bom: Option<bool>,
}

impl WirePart {
    /// The part of wire type `id`; `None` with no part number.
    pub(crate) fn of(doc: &Document, id: &ecad_model::StyleRef) -> Option<WirePart> {
        let field = |k: &str| ecad_model::registry::styles::field_of(doc, &crate::styles::wire::CATALOGUE, id, k, None);
        let text = |k: &str| field(k).and_then(|r| crate::styles::wire::filled(&r));
        Some(WirePart {
            manufacturer_part_no: Some(text("manufacturer_part_no")?),
            manufacturer: text("manufacturer"),
            description: text("description"),
            datasheet: text("datasheet"),
            link: text("link"),
            allowance: allowance(doc, id),
            pack_size: match field("pack_size").map(|r| r.value) {
                Some(Value::Packs(p)) => p.clone(),
                _ => PackSizes::default(),
            },
            on_bom: match field("on_bom").map(|r| r.value) {
                Some(Value::Flag(on)) => Some(on),
                _ => None,
            },
        })
    }

    /// What a wire drawn as `draw` buys; `None` when neither its type nor the one of its size and colour has a part number.
    pub(crate) fn of_wire(doc: &Document, draws: &WireDraws, draw: &WireDraw) -> Option<WirePart> {
        let own = draw.wire_type.as_ref()?;
        let bought = draws.bought_as(doc, draw);
        if let Some(part) = bought.as_ref().and_then(|id| WirePart::of(doc, id)) {
            // How much wire one takes is a matter of the wire's own type, whatever its size.
            return Some(WirePart { allowance: allowance(doc, own), ..part });
        }
        let WirePart { allowance, on_bom, .. } = WirePart::of(doc, own)?;
        Some(WirePart {
            manufacturer_part_no: None,
            manufacturer: None,
            description: None,
            datasheet: None,
            link: None,
            allowance,
            pack_size: PackSizes::default(),
            on_bom,
        })
    }

    /// Whether the BOM set up as `setup` lists its wires.
    pub fn listed(&self, setup: Setup) -> bool {
        self.on_bom.unwrap_or(setup.wires == WiresOnBom::In)
    }
}

/// Metres each wire of wire type `id` is taken to need when it has no length; 0 when none is set.
fn allowance(doc: &Document, id: &ecad_model::StyleRef) -> f64 {
    ecad_model::registry::styles::field_of(doc, &crate::styles::wire::CATALOGUE, id, "allowance", None).map_or(0.0, |r| r.number())
}

/// How the BOM counts a cable: its own part line over its cable type's.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CableBuys {
    pub supplied: Supplied,
    /// Whether it is listed, when it or its type says.
    pub on_bom: Option<bool>,
    pub supplier: Option<String>,
    pub supplier_part_no: Option<String>,
    pub datasheet: Option<String>,
    pub link: Option<String>,
    /// Reel lengths in metres, or pieces of a premade cable.
    pub pack_size: PackSizes,
    /// Its typed length.
    pub length: Option<Qty>,
}

impl CableBuys {
    pub(crate) fn of(doc: &Document, k: CableId) -> CableBuys {
        let Some(cable) = doc.cables().get(&k) else { return CableBuys::default() };
        let (line, _) = crate::cables::part_of(doc, cable);
        CableBuys {
            supplied: crate::cables::supplied(doc, k).0,
            on_bom: line.on_bom.map(|v| v != OnBom::LeftOut),
            supplier: clean(line.supplier()),
            supplier_part_no: clean(line.supplier_part_no()),
            datasheet: clean(line.datasheet()),
            link: clean(line.link()),
            pack_size: line.pack_size,
            length: cable.length.map(|l| Qty(l.0)),
        }
    }

    /// Whether the BOM set up as `setup` lists it.
    pub fn listed(&self, setup: Setup) -> bool {
        self.on_bom.unwrap_or(match setup.cables {
            CablesOnBom::All => true,
            CablesOnBom::Premade => self.supplied == Supplied::Premade,
            CablesOnBom::None => false,
        })
    }
}

/// Whether the BOM lists cable `k`, and whether it would with no tick of its own.
pub fn cable_on_bom(doc: &Document, k: CableId) -> (bool, bool) {
    let setup = Setup::of(doc);
    let now = CableBuys::of(doc, k);
    let of_type = crate::cables::type_of(doc, k).and_then(|id| crate::cables::type_part(doc, &id).on_bom);
    let unset = CableBuys { on_bom: of_type.map(|v| v != OnBom::LeftOut), ..now.clone() };
    (now.listed(setup), unset.listed(setup))
}

/// The metres a group of wires needs, and how sure that is.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct WireMetres {
    /// Thousandths of a metre typed on its wires.
    typed: u64,
    /// The allowances of those with no length, in metres.
    allowed: f64,
    pub wires: usize,
    /// How many are taken at their type's allowance.
    pub estimated: usize,
    /// How many have neither a length nor an allowance.
    pub unknown: usize,
}

impl WireMetres {
    /// One wire more, of a type that allows `allowance` metres.
    pub(crate) fn add(&mut self, length: Option<Qty>, allowance: f64) {
        self.wires += 1;
        match length {
            Some(l) => self.typed = self.typed.saturating_add(l.0),
            None if allowance > 0.0 => {
                self.estimated += 1;
                self.allowed += allowance;
            }
            None => self.unknown += 1,
        }
    }

    /// The metres to buy: the typed lengths as they are, or with an estimate among them rounded up to 0.5 m; 0 when
    /// nothing is known.
    pub fn qty(&self) -> Qty {
        if self.estimated == 0 {
            return Qty(self.typed);
        }
        super::wire_types::up_to_half(self.typed as f64 / 1000.0 + self.allowed)
    }

    /// `12 wires`, and how many are estimated or have no length.
    pub fn words(&self) -> Vec<Sentence> {
        let mut out = vec![if self.wires == 1 { Sentence::new("1 wire") } else { Sentence::new("{n} wires").with("n", self.wires) }];
        if self.estimated > 0 {
            let all = self.estimated == self.wires;
            out.push(if all { Sentence::new("estimate") } else { Sentence::new("{n} estimated").with("n", self.estimated) });
        }
        if self.unknown > 0 {
            let all = self.unknown == self.wires;
            out.push(if all { Sentence::new("no length") } else { Sentence::new("{n} without length").with("n", self.unknown) });
        }
        out
    }
}
