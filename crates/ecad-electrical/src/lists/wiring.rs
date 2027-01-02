//! A cable list's rows as cables, and a wire list's rows on the wires that are drawn.
//!
//! A cable needs no page, so a tag the project has not is a new cable. A wire joins two connection points, so a wire list
//! makes none: each row goes to the drawn wire between its From and To, else to the wire with its number. The rows are
//! planned one after another on a working copy, as a device list's are; each cable and wire then comes out as one op, whole.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ecad_model::connectivity::wiring;
use ecad_model::naming::tag;
use ecad_model::{CableId, Document, IdAllocator, Ledger, ObjectRef, Op, WireId};

use crate::CmdError;
use crate::cables::commands::cables::{CableInput, edit_ops, plan_new};
use crate::devices::tags::TagHigh;
use crate::lists::columns::{Headings, ListField as F, ListKind, letter};
use crate::lists::commands::{CellProblem, FieldChange, ListRow, RowState};
use crate::lists::devices::{decimal, parts};
use crate::lists::file::{MAX_CELL, Row};
use crate::locations::designations::{self, Aspect};
use crate::properties::commands::wires as values;

/// What a row is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum About {
    Cable(CableId),
    Wire(WireId),
}

/// The cables and wires a list makes and changes, as planned so far.
pub(crate) struct WiringRows<'a> {
    before: &'a Document,
    /// The document as the rows so far leave it.
    work: Document,
    ids: &'a mut IdAllocator,
    /// What goes in before them: the types, locations and functions added.
    first: Vec<Op>,
    touched: BTreeSet<About>,
    /// The row each was first met in.
    met: BTreeMap<About, u32>,
    /// The drawn wires by their two ends ([`end_key`]), in order.
    between: HashMap<[String; 2], Vec<WireId>>,
}

fn refused<T>(words: impl Into<String>) -> Result<T, CmdError> {
    Err(CmdError::refused(words.into()))
}

/// A wire end as it is compared: `K1:A1`, `-K01:A1` and `=F1+CP1-K01:a1` are one.
fn end_key(text: &str) -> String {
    let (_, _, bare) = parts(text);
    let (device, point) = bare.split_once(':').unwrap_or((bare, ""));
    format!("{}:{}", tag::key(device.trim()), point.trim().to_uppercase())
}

fn pair(a: String, b: String) -> [String; 2] {
    if a <= b { [a, b] } else { [b, a] }
}

impl<'a> WiringRows<'a> {
    pub(crate) fn new(doc: &'a Document, ids: &'a mut IdAllocator, kind: ListKind) -> Self {
        let mut between: HashMap<[String; 2], Vec<WireId>> = HashMap::new();
        if kind == ListKind::Wires {
            for (id, w) in doc.wires().iter().filter(|(_, w)| w.busbar.is_none()) {
                let [a, b] = w.ends.map(|p| end_key(&crate::wires::words::point_words(doc, p)));
                between.entry(pair(a, b)).or_default().push(*id);
            }
        }
        WiringRows { before: doc, work: doc.clone(), ids, first: Vec::new(), touched: BTreeSet::new(), met: BTreeMap::new(), between }
    }

    /// Put `ops` on the working copy.
    fn put(&mut self, ops: Vec<Op>) -> Result<(), CmdError> {
        for op in ops {
            op.apply(&mut self.work).map_err(CmdError::from)?;
            match &op {
                Op::CreateCable { id, .. } | Op::ModifyCable { id, .. } => _ = self.touched.insert(About::Cable(*id)),
                Op::ModifyWire { id, .. } => _ = self.touched.insert(About::Wire(*id)),
                _ => self.first.push(op),
            }
        }
        Ok(())
    }

    /// `what` is row `row`'s.
    ///
    /// # Errors
    /// An earlier row has it: its first row stands.
    fn once(&mut self, what: About, row: u32) -> Result<(), CmdError> {
        match self.met.get(&what) {
            Some(first) => refused(format!("This {} is in row {first} already.", if matches!(what, About::Cable(_)) { "cable" } else { "wire" })),
            None => {
                self.met.insert(what, row);
                Ok(())
            }
        }
    }

    /// The cable tagged `text`, made when the project has none. Whether it is new.
    fn cable_tagged(&mut self, text: &str, row: u32, ledger: &Ledger, high: &mut TagHigh) -> Result<(CableId, bool), CmdError> {
        if text.is_empty() {
            return refused("There is no tag.");
        }
        let given = match tag::enter(text, crate::defaults::print::tag_style(&self.work))? {
            tag::Entry::Tag(g) => g,
            tag::Entry::Next(_) => return refused("A tag ending in ? names no one cable. Give it its number."),
        };
        if !self.work.components_with(&given.key()).is_empty() {
            return refused(format!("{} is a device in this project.", given.shown()));
        }
        match self.work.cables_with(&given.key()).as_slice() {
            [] => {
                let new = plan_new(ledger, self.ids, high, &CableInput { tag: Some(Some(text.to_string())), ..CableInput::default() })?;
                self.put(new.ops)?;
                self.once(About::Cable(new.id), row)?;
                Ok((new.id, true))
            }
            [one] => self.once(About::Cable(*one), row).map(|()| (*one, false)),
            several => refused(format!("{} cables have this tag. Give each its own first.", several.len())),
        }
    }

    /// One row of a cable list.
    pub(crate) fn cable(&mut self, row: &Row, at: &Headings, comma_is_decimal: bool, ledger: &Ledger, high: &mut TagHigh) -> ListRow {
        let tag_column = at.at(F::Tag);
        let (function, location, bare) = parts(tag_column.map(|i| row.cell(i)).unwrap_or_default());
        let (id, new) = match self.cable_tagged(bare, row.number, ledger, high) {
            Ok(x) => x,
            Err(e) => return unread(row, bare, tag_column, &e),
        };
        let mut out = ListRow { row: row.number, name: Some(crate::cables::cable_title(&self.work, id)), ..ListRow::default() };
        if let Some(i) = tag_column.filter(|_| function.is_some() || location.is_some()) {
            let words = "A cable has no function or location of its own: give From location and To location.".to_string();
            out.problems.push(CellProblem { column: Some(letter(i)), words });
        }
        self.cells(row, at, F::of(ListKind::Cables), &mut out, |all, field, text, unit| {
            let size = at.at(F::Size).map(|i| row.cell(i)).filter(|t| !t.is_empty());
            all.cable_field(id, field, text, unit, size, comma_is_decimal)
        });
        out.state = match (new, out.changes.is_empty()) {
            (true, _) => RowState::New,
            (false, true) => RowState::Same,
            (false, false) => RowState::Changed,
        };
        out
    }

    /// Set each filled cell of `row` that is one of `fields` with `set`: what changed and what did not go in, on `out`.
    fn cells(
        &mut self, row: &Row, at: &Headings, fields: &[F], out: &mut ListRow,
        mut set: impl FnMut(&mut Self, F, &str, Option<&str>) -> Result<Option<FieldChange>, CmdError>,
    ) {
        for field in fields {
            let Some(i) = at.at(*field) else { continue };
            let text = row.cell(i);
            if text.is_empty() {
                continue;
            }
            let done = if text.chars().count() > MAX_CELL {
                refused(format!("The cell has more than {MAX_CELL} characters."))
            } else {
                set(self, *field, text, at.columns.get(i).and_then(|c| c.unit.as_deref()))
            };
            match done {
                Ok(change) => out.changes.extend(change),
                Err(e) => out.problems.push(CellProblem { column: Some(letter(i)), words: e.to_string() }),
            }
        }
    }

    /// Set `field` of cable `id` to `text`; `size`: the row's Size cell, which goes with its cores.
    fn cable_field(
        &mut self, id: CableId, field: F, text: &str, unit: Option<&str>, size: Option<&str>, comma_is_decimal: bool,
    ) -> Result<Option<FieldChange>, CmdError> {
        let mut set = CableInput::default();
        let given = |t: String| Some(Some(t));
        let text = text.to_string();
        let from = self.cable_shown(id, field);
        if from.as_deref().is_some_and(|f| f.eq_ignore_ascii_case(&text)) {
            return Ok(None);
        }
        match field {
            F::Description => set.description = given(text),
            F::Type => set.cable_type = given(text),
            F::Cores => set.cores = given(with_size(&text, size, comma_is_decimal)?),
            // Read with the cores.
            F::Size if !self.work.cables().get(&id).is_some_and(|c| c.offer.is_some()) => {
                return refused("A cable's size goes with its cores: give the Cores too.");
            }
            F::Size => {
                let want = decimal(&text, comma_is_decimal)?;
                let has = self.work.cables().get(&id).and_then(|c| c.offer.as_ref()).and_then(|o| o.size());
                return match ecad_model::objects::wire::WireSize::parse(&want) {
                    Some(s) if has == Some(s) => Ok(None),
                    Some(_) if has.is_none() => refused("The size goes with a count of cores, such as 4G1.5."),
                    Some(_) => refused("The Cores say another size."),
                    None => refused(format!("{want} is not a size: give mm\u{b2} (2.5) or a US size (18 AWG, 250 kcmil).")),
                };
            }
            F::Length => set.length = given(metres(&text, unit, comma_is_decimal)?),
            F::Shield => set.shield = given(text),
            F::Manufacturer => set.manufacturer = given(text),
            F::ManufacturerPartNo => set.manufacturer_part_no = given(text),
            F::Supplier => set.supplier = given(text),
            F::SupplierPartNo => set.supplier_part_no = given(text),
            F::FromLocation | F::ToLocation => {
                if text.starts_with('-') {
                    return refused("This is a device: a cable's end goes to a device when it is drawn. Give the location.");
                }
                set.end_mut(side(field)).location = given(text);
            }
            _ => return Ok(None),
        }
        let mut high = TagHigh::default();
        let (ops, _, _) = edit_ops(&self.work, self.ids, &mut high, id, &set, false)?;
        if ops.is_empty() {
            return Ok(None);
        }
        self.put(ops)?;
        Ok(self.cable_shown(id, field).map(|to| FieldChange { field, from, to }))
    }

    /// `field` of cable `id` as a person reads it; none when it is blank.
    fn cable_shown(&self, id: CableId, field: F) -> Option<String> {
        use ecad_model::objects::devices::{MANUFACTURER_KEY, MANUFACTURER_PART_NO_KEY, SUPPLIER_KEY, SUPPLIER_PART_NO_KEY};
        let c = self.work.cables().get(&id)?;
        match field {
            F::Description => c.description().map(ToString::to_string),
            F::Type => c.cable_type.as_ref().map(|t| ecad_model::registry::styles::name(&self.work, &crate::styles::cable::CATALOGUE, t)),
            F::Cores => crate::cables::cores_shown(&self.work, id).filter(|(_, from)| *from == crate::cables::Source::Here).map(|(text, _)| text),
            F::Length => c.length.map(|l| format!("{l} m")),
            F::Shield => c.shield.map(|s| ecad_model::Word::word(s).to_string()),
            F::Manufacturer => c.value(MANUFACTURER_KEY),
            F::ManufacturerPartNo => c.value(MANUFACTURER_PART_NO_KEY),
            F::Supplier => c.value(SUPPLIER_KEY),
            F::SupplierPartNo => c.value(SUPPLIER_PART_NO_KEY),
            F::FromLocation | F::ToLocation => {
                let end = match side(field) {
                    crate::cables::Side::From => &c.ends.from,
                    crate::cables::Side::To => &c.ends.to,
                };
                designations::designation_of(&self.work, Aspect::Location, &end.location?.hex())
            }
            _ => None,
        }
    }

    /// The drawn wire a row is about: the one between `from` and `to`, else the one numbered `number`.
    fn wire_of(&self, number: &str, from: &str, to: &str) -> Result<WireId, CmdError> {
        if from.is_empty() || to.is_empty() {
            if number.is_empty() {
                return refused("Nothing says which wire this is: give its number, or both its From and To.");
            }
            return crate::wires::words::wire_named(self.before, number);
        }
        let found = self.between.get(&pair(end_key(from), end_key(to))).map(Vec::as_slice).unwrap_or_default();
        match found {
            [] => refused(format!("No wire is drawn between {from} and {to}. Draw it, then import the list again.")),
            [one] => Ok(*one),
            several => {
                let numbered: Vec<WireId> =
                    several.iter().copied().filter(|w| wiring::wire_number(self.before, *w).as_deref() == Some(number)).collect();
                match numbered.as_slice() {
                    [one] => Ok(*one),
                    _ => refused(format!("{} wires run between {from} and {to}, and the number does not say which.", several.len())),
                }
            }
        }
    }

    /// One row of a wire list.
    pub(crate) fn wire(&mut self, row: &Row, at: &Headings, comma_is_decimal: bool, plain: &ecad_model::Style) -> ListRow {
        let cell = |f| at.at(f).map(|i| row.cell(i)).unwrap_or_default();
        let (number, from, to) = (cell(F::Number), cell(F::From), cell(F::To));
        let said = if from.is_empty() && to.is_empty() { number.to_string() } else { format!("{from} \u{2013} {to}") };
        let met = self.wire_of(number, from, to).and_then(|w| self.once(About::Wire(w), row.number).map(|()| w));
        let id = match met {
            Ok(w) => w,
            Err(e) => return unread(row, &said, None, &e),
        };
        let mut out = ListRow { row: row.number, name: Some(ecad_model::naming::text::clip(&said, 60)), ..ListRow::default() };
        self.cells(row, at, F::of(ListKind::Wires), &mut out, |all, field, text, unit| {
            all.wire_field(id, field, text, unit, comma_is_decimal, plain)
        });
        out.state = if out.changes.is_empty() { RowState::Same } else { RowState::Changed };
        out
    }

    /// Set `field` of wire `id` to `text`.
    fn wire_field(
        &mut self, id: WireId, field: F, text: &str, unit: Option<&str>, comma_is_decimal: bool, plain: &ecad_model::Style,
    ) -> Result<Option<FieldChange>, CmdError> {
        let from = self.wire_shown(id, field);
        if from.as_deref().is_some_and(|f| f.eq_ignore_ascii_case(text)) {
            return Ok(None);
        }
        let object = ObjectRef::Wire(id);
        let ops: Vec<Op> = match field {
            F::Number => {
                let text = wiring::valid_number(text).map_err(|e| CmdError::refused(e.to_string()))?;
                let net = self.work.connectivity().net_of_conductor(id);
                if self.work.connectivity().nets_numbered(&text).any(|(n, _)| Some(n) != net) {
                    return refused(format!("{text} is another net's number: change that one first."));
                }
                let choice = crate::wires::commands::wires::NetChoice { conductor: Some(id), ..Default::default() };
                let done = crate::wires::commands::wires::wirenumber(&self.work, self.ids, plain.clone(), &choice, Some(&text), None)?;
                done.ops().0.to_vec()
            }
            F::Size => values::wire_value(&self.work, object, values::SIZE, Some(&decimal(text, comma_is_decimal)?))?.into_iter().collect(),
            F::Colour => values::wire_value(&self.work, object, values::COLOURS, Some(text))?.into_iter().collect(),
            F::Length => values::wire_value(&self.work, object, values::LENGTH, Some(&metres(text, unit, comma_is_decimal)?))?.into_iter().collect(),
            F::Type => {
                let t = crate::styles::find(&self.work, &crate::styles::wire::CATALOGUE, text)?;
                values::wire_type(&self.work, object, "", Some(&t.text()))?.into_iter().collect()
            }
            _ => return Ok(None),
        };
        if ops.is_empty() {
            return Ok(None);
        }
        self.put(ops)?;
        Ok(self.wire_shown(id, field).map(|to| FieldChange { field, from, to }))
    }

    /// `field` of wire `id` itself, as a person reads it; none when it is blank.
    fn wire_shown(&self, id: WireId, field: F) -> Option<String> {
        let w = self.work.wires().get(&id)?;
        match field {
            F::Number => wiring::wire_number(&self.work, id),
            F::Size => w.size.map(|s| s.to_string()),
            F::Colour => w.colours.as_ref().map(ToString::to_string),
            F::Length => w.length.map(|l| format!("{l} m")),
            F::Type => w.wire_type.as_ref().map(|t| ecad_model::registry::styles::name(&self.work, &crate::styles::wire::CATALOGUE, t)),
            _ => None,
        }
    }

    /// The import's ops: what the cables and wires need, then each of them whole.
    pub(crate) fn ops(self) -> Vec<Op> {
        let mut ops = self.first;
        for a in self.touched {
            match a {
                About::Cable(id) => match (self.before.cables().get(&id), self.work.cables().get(&id)) {
                    (None, Some(cable)) => ops.push(Op::CreateCable { id, cable: cable.clone() }),
                    (Some(before), Some(after)) => ops.extend(Op::modify_cable(id, before, after.clone())),
                    _ => {}
                },
                About::Wire(id) => {
                    if let (Some(before), Some(after)) = (self.before.wires().get(&id), self.work.wires().get(&id))
                        && before != after
                    {
                        ops.push(Op::ModifyWire { id, before: before.clone(), after: after.clone() });
                    }
                }
            }
        }
        ops
    }
}

/// A row that names nothing this list can set, and why.
fn unread(row: &Row, name: &str, column: Option<usize>, why: &CmdError) -> ListRow {
    ListRow {
        row: row.number,
        state: RowState::Unread,
        name: Some(ecad_model::naming::text::clip(name, 60)).filter(|n| !n.is_empty()),
        problems: vec![CellProblem { column: column.map(letter), words: why.to_string() }],
        ..ListRow::default()
    }
}

/// Which end an end's field is of.
fn side(field: F) -> crate::cables::Side {
    if field == F::FromLocation { crate::cables::Side::From } else { crate::cables::Side::To }
}

/// The cores `text` with the row's `size`, where they do not say one: `4G` and `1.5` are `4G1.5`; `5` and `1.5` are
/// `5x1.5`, which does not say whether one is the earth. Cores by name take no size.
fn with_size(text: &str, size: Option<&str>, comma_is_decimal: bool) -> Result<String, CmdError> {
    use ecad_model::objects::styles::cable::CoreOffer;
    let text = text.trim();
    let (Some(size), Ok(offer)) = (size, crate::cables::cores::parse_core_offer(text)) else { return Ok(text.to_string()) };
    if offer.size().is_some() || matches!(offer, CoreOffer::BySize(_) | CoreOffer::Listed(_)) {
        return Ok(text.to_string());
    }
    let between = if text.ends_with(|c: char| c.is_ascii_digit()) { "x" } else { "" };
    Ok(format!("{text}{between}{}", decimal(size, comma_is_decimal)?))
}

/// A length in metres, whose heading may give the unit.
fn metres(text: &str, unit: Option<&str>, comma_is_decimal: bool) -> Result<String, CmdError> {
    let text = decimal(text, comma_is_decimal)?;
    match unit.filter(|u| !u.eq_ignore_ascii_case("m") && text.parse::<f64>().is_ok()) {
        Some(u) => refused(format!("{text} {u}: give lengths in metres.")),
        None => Ok(text),
    }
}
