//! The BOM's Wires and cables: what the wires and the cables of the project buy ([`crate::reports::supply`]).

use super::*;
use crate::checks::{Fill, Sentence};
use crate::reports::supply::{Supply, WireMetres};
use ecad_model::objects::styles::cable::Supplied;

/// A wire's row: what it is, its size and colour, and how its metres are known.
const WIRE_ROW: &str = "{what}{size}{colour} ({metres})";
/// A value after the words before it.
const AFTER: &str = " {value}";

impl ReportModels {
    /// The rows of the Wires and cables, the whole project's: the cables by tag, then the wire.
    pub fn wires_and_cables(&self) -> Vec<BomRow> {
        let mut rows = self.cable_bom();
        rows.extend(self.wire_bom());
        rows
    }

    /// A row per part of the cables listed: premade ones by the piece, those cut from a reel by the metre. A cable with no
    /// part number is a row of its own.
    fn cable_bom(&self) -> Vec<BomRow> {
        let setup = self.view.setup;
        if !self.cables.values().any(|r| r.buys.listed(setup)) {
            return Vec::new();
        }
        // The rows, and of each how many of its cables have no length.
        let mut out: Vec<(BomRow, usize)> = Vec::new();
        let mut place: BTreeMap<PartKey, usize> = BTreeMap::new();
        for r in self.cables().into_iter().filter(|r| r.buys.listed(setup)) {
            let premade = r.buys.supplied == Supplied::Premade;
            let said = r.type_description.clone().or_else(|| r.kind.clone()).or_else(|| r.description.clone());
            let one = BomRow {
                section: Section::WiresAndCables,
                qty: if premade { Qty::ONE } else { r.buys.length.unwrap_or_default() },
                metres: !premade,
                tags: vec![r.tag.clone().unwrap_or_else(|| "?".into())],
                worked: said.is_none().then(|| Sentence::new("Cable")),
                description: said.or_else(|| Some("Cable".into())),
                described: r.type_description.is_some(),
                manufacturer: r.manufacturer.clone(),
                manufacturer_part_no: r.manufacturer_part_no.clone(),
                article: r.buys.supplier_part_no.clone().map(Agreed::All),
                supplier: r.buys.supplier.clone().map(Agreed::All),
                datasheet: r.buys.datasheet.clone().map(Agreed::All),
                link: r.buys.link.clone().map(Agreed::All),
                pack_size: r.buys.pack_size.clone(),
                supply: Some(Supply::Cable(r.cable)),
                cables: vec![r.cable],
                item: true,
                ..BomRow::default()
            };
            let without = usize::from(!premade && r.buys.length.is_none());
            let at = one.part_key().map(|k| *place.entry(k).or_insert(out.len()));
            match at.and_then(|i| out.get_mut(i)) {
                Some((row, n)) => {
                    row.take_in(one);
                    *n += without;
                }
                None => out.push((one, without)),
            }
        }
        out.into_iter()
            .map(|(mut row, without)| {
                if without > 0 {
                    let said = row.description_words();
                    let all = row.tags.len();
                    let words = if without == all {
                        Sentence::new("{cable} (no length)").with("cable", said)
                    } else {
                        Sentence::new("{cable} ({without} of {all} without length)").with("cable", said).with("without", without).with("all", all)
                    };
                    row.description = Some(words.english());
                    row.worked = Some(words);
                }
                row
            })
            .collect()
    }

    /// A row per part, size and colour of the wire listed, among wires whose type has a part number; the part is blank when
    /// no type of the wire's size has one. Its metres ([`WireMetres`]), with how many wires and how many are estimated in the description. No Qty when nothing is known.
    fn wire_bom(&self) -> Vec<BomRow> {
        let setup = self.view.setup;
        let mut groups: BTreeMap<_, (WireMetres, Option<String>, PackSizes, [Option<String>; 4])> = BTreeMap::new();
        for w in self.wires.values() {
            let Some(p) = w.part.as_ref().filter(|p| p.listed(setup)) else { continue };
            let key = (
                p.manufacturer_part_no.clone(),
                p.manufacturer.clone(),
                w.colour.clone().unwrap_or_default(),
                w.cross_section.clone().unwrap_or_default(),
            );
            let g =
                groups.entry(key).or_insert_with(|| (WireMetres::default(), p.description.clone(), PackSizes::default(), [None, None, None, None]));
            g.0.add(w.length, p.allowance);
            g.2.add(&p.pack_size);
            for (kept, own) in g.3.iter_mut().zip([&p.datasheet, &p.link, &p.supplier, &p.supplier_part_no]).filter(|(kept, _)| kept.is_none()) {
                kept.clone_from(own);
            }
        }
        let given = |t: String| (!t.is_empty()).then_some(t);
        groups
            .into_iter()
            .map(|((pn, manufacturer, colour, size), (metres, description, pack_size, [datasheet, link, supplier, supplier_part_no]))| {
                let (colour, size) = (given(colour), given(size));
                let shown = colour.as_deref().map(|c| ecad_model::connectivity::wiring::colour_text(self.colour_style, c));
                let what = description.map_or(Fill::Word("Wire"), Fill::Text);
                let after = |v: Sentence| Sentence::new(AFTER).with("value", v);
                let size_said = size.clone().map_or_else(Sentence::none, |s| after(Sentence::subject(s)));
                let colour_said = shown.map_or_else(Sentence::none, |c| after(crate::language::colour(&c)));
                let words = Sentence::new(WIRE_ROW)
                    .with("what", what)
                    .with("size", size_said)
                    .with("colour", colour_said)
                    .with("metres", Fill::Saids(metres.words()));
                BomRow {
                    section: Section::WiresAndCables,
                    qty: metres.qty(),
                    metres: true,
                    description: Some(words.english()),
                    worked: Some(words),
                    described: pn.is_some(),
                    manufacturer,
                    manufacturer_part_no: pn,
                    article: supplier_part_no.map(Agreed::All),
                    supplier: supplier.map(Agreed::All),
                    datasheet: datasheet.map(Agreed::All),
                    link: link.map(Agreed::All),
                    pack_size,
                    supply: Some(Supply::Wire { size, colour }),
                    item: true,
                    ..BomRow::default()
                }
            })
            .collect()
    }
}
