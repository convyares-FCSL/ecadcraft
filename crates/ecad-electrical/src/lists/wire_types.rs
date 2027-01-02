//! A manufacturer's table of wire as the sizes of wire types: one size a row, or one size and colour.
//!
//! # Semantics
//! - A row goes to the wire type its Type cell names, else to the one the call gives. A name the project has not is a new type.
//! - A size may stand in several rows, one for each colour with its part number. Its figures are the size's: a row that gives
//!   another figure than an earlier one does not change it, and says which row did.
//! - A figure is read in the unit its heading ends with, in brackets or not (`Weight (lb/1000 ft)`), else in ECAD's own: mm, kg/km and
//!   Ω/km. A unit that is not known is said, and the figure left out.
//! - What a row leaves blank stays as it is.

use std::collections::{BTreeMap, HashMap};

use ecad_model::geometry::units::{Amps, KgPerKm, Mm, OhmsPerKm};
use ecad_model::objects::styles::wire_sizes::{SizeColour, SizeLine};
use ecad_model::objects::styles::{StyleBody, StyleRecord};
use ecad_model::objects::wire::{Colours, WireSize};
use ecad_model::{Document, IdAllocator, Op, StyleCatalogue, StyleLayer, StyleRef};

use crate::CmdError;
use crate::lists::columns::{Headings, ListField as F, ListKind, letter, unit_words};
use crate::lists::commands::{CellProblem, FieldChange, ListRow, RowState};
use crate::lists::devices::decimal;
use crate::lists::file::{MAX_CELL, Row};
use crate::styles::{self, wire};

/// Feet in a kilometre, by the thousand.
const KM_PER_1000_FT: f64 = 0.3048;
/// Kilogrammes in a pound.
const KG_PER_LB: f64 = 0.453_592_37;
const MM_PER_INCH: f64 = 25.4;

/// The units a figure of `field` may be given in, as [`unit_words`] writes them, and what one is in ECAD's own; the first is that one.
fn units(field: F) -> &'static [(&'static str, f64)] {
    match field {
        F::Amps => &[("a", 1.0), ("amps", 1.0)],
        F::OutsideDiameter => &[("mm", 1.0), ("in", MM_PER_INCH), ("inch", MM_PER_INCH), ("inches", MM_PER_INCH)],
        F::Weight | F::Copper => &[
            ("kg/km", 1.0),
            ("g/m", 1.0),
            ("kg/100m", 10.0),
            ("kg/m", 1000.0),
            ("lb/1000ft", KG_PER_LB / KM_PER_1000_FT),
            ("lbs/1000ft", KG_PER_LB / KM_PER_1000_FT),
            ("lb/kft", KG_PER_LB / KM_PER_1000_FT),
            ("lbs/kft", KG_PER_LB / KM_PER_1000_FT),
        ],
        F::Resistance => &[
            ("ohm/km", 1.0),
            ("ohms/km", 1.0),
            ("mohm/m", 1.0),
            ("ohm/1000ft", 1.0 / KM_PER_1000_FT),
            ("ohms/1000ft", 1.0 / KM_PER_1000_FT),
            ("ohm/kft", 1.0 / KM_PER_1000_FT),
            ("ohms/kft", 1.0 / KM_PER_1000_FT),
        ],
        _ => &[],
    }
}

/// Whether `text`, as [`unit_words`] writes it, is a unit a wire's figure or its size is given in.
pub(crate) fn is_unit(text: &str) -> bool {
    matches!(text, "mm\u{b2}" | "mm2" | "awg" | "kcmil" | "mcm")
        || [F::Amps, F::OutsideDiameter, F::Weight, F::Resistance].into_iter().any(|f| units(f).iter().any(|(u, _)| *u == text))
}

fn refused<T>(words: impl Into<String>) -> Result<T, CmdError> {
    Err(CmdError::refused(words.into()))
}

/// A number with what stands after it.
fn split_unit(text: &str) -> (&str, &str) {
    let end = text.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(text.len());
    text.split_at(end)
}

/// The figure `text` of `field` in ECAD's own unit: with the unit written after it, else the one its heading gives.
fn figure(field: F, text: &str, heading: Option<&str>, comma_is_decimal: bool) -> Result<f64, CmdError> {
    let text = decimal(text, comma_is_decimal)?;
    let (number, after) = split_unit(&text);
    let after = unit_words(after);
    let unit = Some(after.as_str()).filter(|u| !u.is_empty()).or(heading);
    let known = units(field);
    let times = match unit {
        None => 1.0,
        Some(u) => match known.iter().find(|(k, _)| *k == u) {
            Some((_, times)) => *times,
            None => return refused(format!("The unit {u} is not known here: give {}.", known.first().map_or("", |(k, _)| k))),
        },
    };
    let Some(x) = number.parse::<f64>().ok().filter(|x| x.is_finite() && *x > 0.0) else {
        return refused(format!("\"{}\" is no number above 0.", ecad_model::naming::text::clip(&text, 24)));
    };
    // Four places: a figure turned from another unit has no more to say, and one in ECAD's own stays as written.
    Ok(if times == 1.0 { x } else { (x * times * 10_000.0).round() / 10_000.0 })
}

/// A wire type the rows change: as it is stored in the project, and as they leave it.
struct Kept {
    before: Option<StyleRecord>,
    after: StyleRecord,
}

/// The sizes a table gives wire types, as planned so far.
pub(crate) struct WireTypeRows<'a> {
    doc: &'a Document,
    ids: &'a mut IdAllocator,
    /// The wire type of a row that names none.
    into: Option<String>,
    comma_is_decimal: bool,
    types: BTreeMap<StyleRef, Kept>,
    /// The types made, by their name in lower case.
    made: HashMap<String, StyleRef>,
    /// The row that gave each figure, and each colour's part number.
    given: HashMap<(StyleRef, String, F, String), u32>,
}

impl<'a> WireTypeRows<'a> {
    pub(crate) fn new(doc: &'a Document, ids: &'a mut IdAllocator, into: Option<String>, comma_is_decimal: bool) -> Self {
        WireTypeRows { doc, ids, into, comma_is_decimal, types: BTreeMap::new(), made: HashMap::new(), given: HashMap::new() }
    }

    /// The wire type `name` says, made when the project has none of that name.
    fn type_named(&mut self, name: &str) -> Result<StyleRef, CmdError> {
        if name.is_empty() {
            return refused("Nothing says which wire type this is: give a column Type, or pick the type the table is of.");
        }
        let key = name.to_lowercase();
        if let Some(id) = self.made.get(&key) {
            return Ok(id.clone());
        }
        if let Ok(id) = styles::find(self.doc, &wire::CATALOGUE, name) {
            if !self.types.contains_key(&id) {
                let before = ecad_model::registry::styles::record(self.doc, StyleLayer::Project, StyleCatalogue::Wire, &id).cloned();
                let after = before.clone().unwrap_or_else(|| StyleRecord::empty(StyleCatalogue::Wire));
                self.types.insert(id.clone(), Kept { before, after });
            }
            return Ok(id);
        }
        let id = StyleRef::Own(self.ids.fresh::<u128>());
        let after = StyleRecord::new(name, StyleBody::Wire(ecad_model::objects::styles::WireType::default()));
        styles::check_record(self.doc, &wire::CATALOGUE, &id, StyleLayer::Project, &after)?;
        self.types.insert(id.clone(), Kept { before: None, after });
        self.made.insert(key, id.clone());
        Ok(id)
    }

    /// The line of `size` in type `id` as the rows so far leave it.
    fn line(&self, id: &StyleRef, size: WireSize) -> Option<SizeLine> {
        let own = self.types.get(id).and_then(|k| k.after.body.wire()).and_then(|w| w.sizes.line(size)).cloned();
        own.or_else(|| wire::size_line(self.doc, id, size))
    }

    /// `row` gives `what` of `size` in type `id` first, or says the same as the row that did.
    ///
    /// # Errors
    /// An earlier row gave another value, which stands.
    fn first_given(&mut self, key: (StyleRef, String, F, String), row: u32, differs: bool) -> Result<(), CmdError> {
        match self.given.get(&key) {
            Some(first) if differs => refused(format!("Row {first} gives another: the first stands.")),
            Some(_) => Ok(()),
            None => {
                self.given.insert(key, row);
                Ok(())
            }
        }
    }

    /// One row of the table.
    pub(crate) fn row(&mut self, row: &Row, at: &Headings) -> ListRow {
        let cell = |f: F| at.at(f).map(|i| row.cell(i)).unwrap_or_default();
        let name = if cell(F::Type).is_empty() { self.into.clone().unwrap_or_default() } else { cell(F::Type).trim().to_string() };
        let said = ecad_model::naming::text::clip(format!("{name} {}", cell(F::Size)).trim(), 60).to_string();
        let unread = |column: Option<usize>, why: String| ListRow {
            row: row.number,
            state: RowState::Unread,
            name: Some(said.clone()).filter(|n| !n.is_empty()),
            problems: vec![CellProblem { column: column.map(letter), words: why }],
            ..ListRow::default()
        };
        // The size before the type, so that a line of text under the table makes no type.
        let size = match self.size(cell(F::Size), at) {
            Ok(s) => s,
            Err(e) => return unread(at.at(F::Size), e.to_string()),
        };
        let id = match self.type_named(&name) {
            Ok(id) => id,
            Err(e) => return unread(at.at(F::Type), e.to_string()),
        };
        let was = self.line(&id, size);
        let mut line = was.clone().unwrap_or_else(|| SizeLine::new(size));
        let mut out = ListRow { row: row.number, name: Some(format!("{name} {}", size.shown())), ..ListRow::default() };
        for field in F::of(ListKind::WireTypes).iter().filter(|f| !matches!(f, F::Type | F::Size)) {
            let Some(i) = at.at(*field) else { continue };
            let text = row.cell(i).trim();
            if text.is_empty() {
                continue;
            }
            let heading = at.columns.get(i).and_then(|c| c.unit.as_deref());
            let done = if text.chars().count() > MAX_CELL {
                refused(format!("The cell has more than {MAX_CELL} characters."))
            } else {
                self.set(&id, &mut line, *field, text, heading, cell(F::Colour), row.number)
            };
            match done {
                Ok(change) => out.changes.extend(change),
                Err(e) => out.problems.push(CellProblem { column: Some(letter(i)), words: e.to_string() }),
            }
        }
        if was.as_ref() != Some(&line) {
            let put = match self.types.get_mut(&id).map(|k| &mut k.after.body) {
                Some(StyleBody::Wire(w)) => w.sizes.put(line).map_err(|e| CmdError::refused(e.to_string())),
                _ => Err(CmdError::refused(format!("{name} is no wire type."))),
            };
            if let Err(why) = put {
                return unread(None, why.to_string());
            }
        }
        out.state = match (was.is_none(), out.changes.is_empty()) {
            (true, _) => RowState::New,
            (false, true) => RowState::Same,
            (false, false) => RowState::Changed,
        };
        out
    }

    /// The size `text` says; a bare number under a heading of AWG or kcmil is one of those.
    fn size(&self, text: &str, at: &Headings) -> Result<WireSize, CmdError> {
        if text.is_empty() {
            return refused("There is no size.");
        }
        let text = decimal(text, self.comma_is_decimal)?;
        let column = at.at(F::Size).and_then(|i| at.columns.get(i));
        let heading = column.map(|c| format!("{} {}", c.heading, c.unit.as_deref().unwrap_or_default()).to_lowercase()).unwrap_or_default();
        let units: Vec<&str> = ["awg", "kcmil", "mcm"].into_iter().filter(|u| heading.contains(u)).collect();
        let bare = !text.contains(char::is_alphabetic);
        // No number is a size in both: a gauge ends at 40, and kcmil starts at 250.
        let size =
            if bare && !units.is_empty() { units.iter().find_map(|u| WireSize::parse(&format!("{text} {u}"))) } else { WireSize::parse(&text) };
        size.ok_or_else(|| {
            CmdError::refused(format!(
                "\"{}\" is not a size: give mm\u{b2} (2.5) or a US size (18 AWG, 250 kcmil).",
                ecad_model::naming::text::clip(&text, 24)
            ))
        })
    }

    /// Sets `field` of `line`, of type `id`, to `text`; `colours`: the row's Colour cell.
    #[expect(clippy::too_many_arguments)]
    fn set(
        &mut self, id: &StyleRef, line: &mut SizeLine, field: F, text: &str, heading: Option<&str>, colours: &str, row: u32,
    ) -> Result<Option<FieldChange>, CmdError> {
        let of = |colour: &str| (id.clone(), line.size.to_string(), field, colour.to_string());
        let change = |from: Option<String>, to: String| (from.as_ref() != Some(&to)).then_some(FieldChange { field, from, to });
        match field {
            F::Colour => {
                let had: Vec<String> = line.colours.iter().map(|c| c.colours.to_string()).collect();
                for c in read_colours(text)? {
                    if line.colour(&c).is_none() {
                        line.colours.push(SizeColour::new(c));
                    }
                }
                let now: Vec<String> = line.colours.iter().map(|c| c.colours.to_string()).collect();
                Ok(change(Some(had.join(", ")).filter(|h| !h.is_empty()), now.join(", ")))
            }
            F::ManufacturerPartNo | F::SupplierPartNo => {
                let one = match read_colours(colours).unwrap_or_default().as_slice() {
                    [one] => one.clone(),
                    [] => return refused("A part number is that of a size in a colour: give the Colour too."),
                    _ => return refused("A part number is that of one colour: give each colour a row of its own."),
                };
                let no = ecad_model::naming::text::Text::new(text).map_err(|e| CmdError::refused(format!("{e}.")))?;
                let key = of(&one.to_string());
                let Some(c) = line.colours.iter_mut().find(|c| c.colours == one) else { return Ok(None) };
                let kept = if field == F::ManufacturerPartNo { &mut c.manufacturer_part_no } else { &mut c.supplier_part_no };
                let from = kept.as_ref().map(ToString::to_string);
                self.first_given(key, row, from.as_deref() != Some(text))?;
                *kept = Some(no);
                Ok(change(from, text.to_string()))
            }
            F::Datasheet => {
                let from = line.datasheet.as_ref().map(ToString::to_string);
                let to = crate::reports::commands::parts::web_address(ecad_model::objects::parts::DATASHEET, Some(text))?;
                self.first_given(of(""), row, line.datasheet != to)?;
                line.datasheet = to;
                Ok(line.datasheet.as_ref().and_then(|d| change(from, d.to_string())))
            }
            _ => {
                let x = figure(field, text, heading, self.comma_is_decimal)?;
                let from = figure_of(line, field);
                let mut after = line.clone();
                match field {
                    F::Amps if x > crate::devices::ratings::parse::MAX_AMPS => {
                        return refused(format!("The current is at most {} A.", crate::devices::ratings::parse::MAX_AMPS));
                    }
                    F::Amps => after.amps = Some(Amps(x)),
                    F::Resistance => after.resistance = Some(OhmsPerKm(x)),
                    F::OutsideDiameter => after.outside_diameter = Some(Mm(x)),
                    F::Weight => after.weight = Some(KgPerKm(x)),
                    F::Copper => after.copper = Some(KgPerKm(x)),
                    _ => return Ok(None),
                }
                after.check().map_err(|e| CmdError::refused(format!("{e}.")))?;
                self.first_given(of(""), row, after != *line)?;
                *line = after;
                Ok(figure_of(line, field).and_then(|to| change(from, to)))
            }
        }
    }

    /// The import's ops: each type once, whole.
    pub(crate) fn ops(self) -> Vec<Op> {
        let blank = StyleRecord::empty(StyleCatalogue::Wire);
        let changed = self.types.into_iter().filter(|(_, k)| match &k.before {
            Some(before) => *before != k.after,
            None => k.after != blank,
        });
        changed
            .map(|(id, k)| Op::SetStyle { layer: StyleLayer::Project, catalogue: StyleCatalogue::Wire, id, before: k.before, after: Some(k.after) })
            .collect()
    }
}

/// Figure `field` of `line`, with its unit.
fn figure_of(line: &SizeLine, field: F) -> Option<String> {
    match field {
        F::Amps => line.amps.map(|v| v.to_string()),
        F::Resistance => line.resistance.map(|v| v.to_string()),
        F::OutsideDiameter => line.outside_diameter.map(|v| v.to_string()),
        F::Weight => line.weight.map(|v| v.to_string()),
        F::Copper => line.copper.map(|v| v.to_string()),
        _ => None,
    }
}

/// The colours `text` lists, a comma, a semicolon or a new line between them.
fn read_colours(text: &str) -> Result<Vec<Colours>, CmdError> {
    let each = text.split([',', ';', '\n']).map(str::trim).filter(|t| !t.is_empty());
    each.map(|t| Colours::parse(t).ok_or_else(|| CmdError::refused(format!("\"{}\" is no wire colour.", ecad_model::naming::text::clip(t, 24)))))
        .collect()
}
