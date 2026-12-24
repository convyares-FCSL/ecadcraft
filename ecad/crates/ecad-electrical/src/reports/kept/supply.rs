//! The BOM's Wires and cables: what the wires and the cables of the project buy ([`crate::reports::supply`]).

use super::*;
use crate::reports::supply::{Supply, WireMetres};
use ecad_model::objects::styles::cable::Supplied;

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
            let one = BomRow {
                section: Section::WiresAndCables,
                qty: if premade { Qty::ONE } else { r.buys.length.unwrap_or_default() },
                metres: !premade,
                tags: vec![r.tag.clone().unwrap_or_else(|| "?".into())],
                description: r.type_description.clone().or_else(|| r.kind.clone()).or_else(|| r.description.clone()).or_else(|| Some("Cable".into())),
                described: r.type_description.is_some(),
                maker: r.maker.clone(),
                part_number: r.part_number.clone(),
                article: r.buys.article_number.clone().map(Agreed::All),
                supplier: r.buys.supplier.clone().map(Agreed::All),
                packs: r.buys.packs.clone(),
                supply: Some(Supply::Cable(r.cable)),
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
                    let said = row.description.take().unwrap_or_default();
                    let all = row.tags.len();
                    row.description =
                        Some(if without == all { format!("{said} (no length)") } else { format!("{said} ({without} of {all} without length)") });
                }
                row
            })
            .collect()
    }

    /// A row per part, size and colour of the wire listed, among wires whose type has a part number: its metres
    /// ([`WireMetres`]), with how many wires and how many are estimated in the description. No Qty when nothing is known.
    fn wire_bom(&self) -> Vec<BomRow> {
        let setup = self.view.setup;
        let mut groups: BTreeMap<_, (WireMetres, Option<String>, PackSizes)> = BTreeMap::new();
        for w in self.wires.values() {
            let Some(p) = w.part.as_ref().filter(|p| p.listed(setup)) else { continue };
            let key = (p.part_number.clone(), p.maker.clone(), w.colour.clone().unwrap_or_default(), w.cross_section.clone().unwrap_or_default());
            let g = groups.entry(key).or_insert_with(|| (WireMetres::default(), p.description.clone(), PackSizes::default()));
            g.0.add(w.length, p.allowance);
            g.2.add(&p.packs);
        }
        let given = |t: String| (!t.is_empty()).then_some(t);
        groups
            .into_iter()
            .map(|((pn, maker, colour, size), (metres, description, packs))| {
                let (colour, size) = (given(colour), given(size));
                let shown = colour.as_deref().map(|c| ecad_model::connectivity::wiring::colour_text(self.colour_style, c));
                let what =
                    [Some(description.unwrap_or_else(|| "Wire".into())), size.clone(), shown].into_iter().flatten().collect::<Vec<_>>().join(" ");
                BomRow {
                    section: Section::WiresAndCables,
                    qty: metres.qty(),
                    metres: true,
                    description: Some(format!("{what} ({})", metres.words())),
                    described: true,
                    maker,
                    part_number: Some(pn),
                    packs,
                    supply: Some(Supply::Wire { size, colour }),
                    item: true,
                    ..BomRow::default()
                }
            })
            .collect()
    }
}
