//! A device list's rows as devices: a new device for a tag the project has not, and the fields a row gives.
//!
//! The rows are planned one after another on a working copy of the document, so a later row sees what an earlier one made.
//! Each device then comes out as one op, whole. One pass over the rows; nothing here looks through the project per row.

use std::collections::{BTreeMap, HashMap};

use ecad_model::naming::tag;
use ecad_model::{DefinitionId, Device, DeviceId, DeviceType, Document, IdAllocator, Language, ObjectRef, Op};

use crate::CmdError;
use crate::language::Prints;
use crate::lists::columns::{Headings, ListField, ListField as F, letter};
use crate::lists::commands::{CellProblem, FieldChange, ListRow, RowState};
use crate::lists::file::{MAX_CELL, Row};
use crate::locations::designations::{self, Aspect};
use crate::reports::commands::parts::{PartsetParams, planned_main};
use crate::symbols::Starter;

/// A symbol a Symbol column can name.
#[derive(Debug, Clone, Copy)]
enum Named {
    Starter(&'static Starter),
    Project(DefinitionId),
}

/// The devices a list makes and changes, as planned so far.
pub(crate) struct Devices<'a> {
    /// The document as the rows so far leave it.
    pub(crate) work: Document,
    pub(crate) ids: &'a mut IdAllocator,
    /// What goes in before the devices: the symbols embedded and the locations and functions added.
    pub(crate) first: Vec<Op>,
    before: &'a Document,
    pending: designations::Pending,
    /// The key of each location and function met, by its text.
    tags: HashMap<(bool, String), Result<String, CmdError>>,
    symbols: HashMap<String, Option<Named>>,
    /// The devices touched, in order.
    order: Vec<DeviceId>,
    /// The row each device was first met in.
    met: BTreeMap<DeviceId, u32>,
}

/// A full designation's parts: `=F1+CP1-K01` is `=F1`, `+CP1` and `-K01`.
pub(crate) fn parts(text: &str) -> (Option<&str>, Option<&str>, &str) {
    let t = text.trim();
    let Some((place, _)) = t.rsplit_once('-').filter(|_| t.starts_with(['=', '+'])) else { return (None, None, t) };
    let tag = t.get(place.len()..).unwrap_or_default();
    let (function, location) = match place.find('+') {
        Some(i) => (place.get(..i).unwrap_or_default(), place.get(i..).unwrap_or_default()),
        None => (place, ""),
    };
    let said = |s: &'_ str| !s.trim().is_empty();
    (Some(function).filter(|s| said(s)), Some(location).filter(|s| said(s)), tag)
}

/// `text` with the decimal comma of a number written as a point.
///
/// # Errors
/// `1,234` where the list's cells are apart by commas or come from Excel: a decimal or a thousand.
pub(crate) fn decimal(text: &str, comma_is_decimal: bool) -> Result<String, CmdError> {
    let t = text.trim();
    let end = t.find(|c: char| !c.is_ascii_digit() && !matches!(c, ',' | '.')).unwrap_or(t.len());
    let (number, rest) = t.split_at(end);
    let Some((whole, part)) = number.split_once(',') else { return Ok(t.to_string()) };
    let digits = ecad_model::naming::words::is_digits;
    if !digits(whole) || !digits(part) || (part.len() == 3 && !comma_is_decimal) {
        return Err(CmdError::refused(format!("{number} may be a decimal or a thousand: write it with a decimal point and no other mark.")));
    }
    Ok(format!("{whole}.{part}{rest}"))
}

impl<'a> Devices<'a> {
    pub(crate) fn new(doc: &'a Document, ids: &'a mut IdAllocator) -> Self {
        Devices {
            work: doc.clone(),
            ids,
            first: Vec::new(),
            before: doc,
            pending: designations::Pending::default(),
            tags: HashMap::new(),
            symbols: symbols(doc),
            order: Vec::new(),
            met: BTreeMap::new(),
        }
    }

    /// Put `op` on the working copy.
    pub(crate) fn put(&mut self, op: &Op) -> Result<(), CmdError> {
        op.apply(&mut self.work).map_err(CmdError::from)
    }

    /// Device `id` as it is now, changed to `after`.
    fn set(&mut self, id: DeviceId, after: Device) -> Result<(), CmdError> {
        let Some(before) = self.work.devices().get(&id).cloned() else { return Err(CmdError::NotFound(ecad_model::Noun::Device)) };
        if before == after { Ok(()) } else { self.put(&Op::ModifyDevice { id, before, after }) }
    }

    /// The definition of starter `s`, embedded when it is not yet.
    fn starter(&mut self, s: &Starter) -> Result<DefinitionId, CmdError> {
        let mut ops = Vec::new();
        let id = crate::symbols::drawn::definition_for(&self.work, self.ids, s, &mut ops)?;
        for op in ops {
            self.put(&op)?;
            self.first.push(op);
        }
        Ok(id)
    }

    /// The tag `text` is.
    fn given(&self, text: &str) -> Result<tag::Given, CmdError> {
        match tag::enter(text, crate::defaults::print::tag_style(&self.work))? {
            tag::Entry::Tag(g) => Ok(g),
            tag::Entry::Next(_) => Err(CmdError::refused("A tag ending in ? names no one device. Give it its number.")),
        }
    }

    /// The row device `id` was first met in.
    pub(crate) fn first_met(&self, id: DeviceId) -> Option<u32> {
        self.met.get(&id).copied()
    }

    /// Device `id` is changed by the list, whether or not a row names it.
    pub(crate) fn touched(&mut self, id: DeviceId) {
        if let std::collections::btree_map::Entry::Vacant(first) = self.met.entry(id) {
            first.insert(0);
            self.order.push(id);
        }
    }

    /// A new device of starter `s` with the tag `given`, a slot shaped as `slot` says; on no page.
    pub(crate) fn made(&mut self, given: &tag::Given, s: &'static Starter, slot: Option<crate::plc::types::NewSlot>) -> Result<DeviceId, CmdError> {
        let definition = self.starter(s)?;
        let device_type = crate::devices::placing::declared(&self.work, s);
        let id: DeviceId = self.ids.fresh();
        let device = crate::devices::with_given(
            Device {
                definition: Some(definition),
                network_connections: crate::devices::network::starting(&self.work, &device_type),
                device_type,
                ..Device::default()
            },
            given,
        )?;
        let mut ops = [Op::CreateDevice { id, device }];
        if let Some(slot) = slot {
            crate::plc::types::shape_new_slot(&self.work, &mut ops, id, slot)?;
        }
        ops.iter().try_for_each(|op| self.put(op))?;
        self.touched(id);
        Ok(id)
    }

    /// A new PLC node with the tag `text`, which no other device or cable has, holding slot `slot` at its first place.
    pub(crate) fn node_of(&mut self, text: &str, slot: DeviceId) -> Result<DeviceId, CmdError> {
        let given = self.given(text)?;
        let key = given.key();
        if !self.work.components_with(&key).is_empty() || !self.work.cables_with(&key).is_empty() {
            return Err(CmdError::refused(format!("{} is something else in this project, not a node.", given.shown())));
        }
        let mut ops = Vec::new();
        let id = crate::plc::node::start(&self.work, self.ids, &mut ops, &given.placed(), slot, 0)?;
        ops.iter().try_for_each(|op| self.put(op))?;
        self.touched(id);
        Ok(id)
    }

    /// The device tagged `text`: the project's own, or a new one with that tag. Whether it is new.
    ///
    /// # Errors
    /// Text that is no tag, or a tag a cable or several devices have.
    pub(crate) fn tagged(&mut self, text: &str, row: u32) -> Result<(DeviceId, bool), CmdError> {
        let given = self.given(text)?;
        let key = given.key();
        if let Some(cable) = self.work.cables_with(&key).first() {
            let name = crate::devices::tags::cable_tag_shown_of(&self.work, *cable).unwrap_or_default();
            return Err(CmdError::refused(format!("{name} is a cable in this project.")));
        }
        let id = match self.work.components_with(&key).as_slice() {
            [] => {
                let id: DeviceId = self.ids.fresh();
                let device = crate::devices::with_given(Device::default(), &given.placed())?;
                self.put(&Op::CreateDevice { id, device })?;
                id
            }
            [one] => *one,
            several => return Err(CmdError::refused(format!("{} devices have this tag. Give each its own first.", several.len()))),
        };
        if let std::collections::btree_map::Entry::Vacant(first) = self.met.entry(id) {
            first.insert(row);
            self.order.push(id);
        }
        Ok((id, !self.before.devices().contains_key(&id)))
    }

    /// One row of a device list.
    pub(crate) fn row(&mut self, row: &Row, at: &Headings, comma_is_decimal: bool) -> ListRow {
        let mut out = ListRow { row: row.number, ..ListRow::default() };
        let tag_column = at.at(F::Tag);
        let typed = tag_column.map(|i| row.cell(i)).unwrap_or_default();
        out.name = Some(ecad_model::naming::text::clip(typed, 60)).filter(|t| !t.is_empty());
        let (function, location, bare) = parts(typed);
        let met = if bare.is_empty() { Err(CmdError::refused("There is no tag.")) } else { self.known_once(bare, row.number) };
        let (id, new) = match met {
            Ok(x) => x,
            Err(e) => {
                out.state = RowState::Unread;
                out.problems.push(CellProblem { column: tag_column.map(letter), words: e.to_string() });
                return out;
            }
        };
        out.name = crate::devices::tags::tag_shown_of(&self.work, id);
        // The symbol first: it says what ratings the device can have.
        let mut given: Vec<(usize, F, String)> = Vec::new();
        for (field, said) in [(F::Function, function), (F::Location, location)] {
            if let (Some(i), Some(said)) = (tag_column, said) {
                given.push((i, field, said.to_string()));
            }
        }
        for field in ListField::of(crate::lists::columns::ListKind::Devices).iter().filter(|f| **f != F::Tag) {
            if let Some(i) = at.at(*field)
                && !row.cell(i).is_empty()
            {
                given.retain(|(_, f, _)| f != field);
                given.push((i, *field, row.cell(i).to_string()));
            }
        }
        given.sort_by_key(|(_, f, _)| *f != F::Symbol);
        for (i, field, text) in given {
            let unit = at.columns.get(i).and_then(|c| c.unit.as_deref());
            match self.field(id, field, &text, unit, comma_is_decimal) {
                Ok(Some(change)) => out.changes.push(change),
                Ok(None) => {}
                Err(e) => out.problems.push(CellProblem { column: Some(letter(i)), words: e.to_string() }),
            }
        }
        out.changes.sort_by_key(|c| c.field);
        out.state = match (new, out.changes.is_empty()) {
            (true, _) => RowState::New,
            (false, true) => RowState::Same,
            (false, false) => RowState::Changed,
        };
        out
    }

    /// [`Devices::tagged`], refusing a tag an earlier row has.
    fn known_once(&mut self, text: &str, row: u32) -> Result<(DeviceId, bool), CmdError> {
        let had = self.order.len();
        let met = self.tagged(text, row);
        if let Ok((id, _)) = met
            && self.order.len() == had
        {
            // Met before: its first row stands.
            let first = self.met.get(&id).copied().unwrap_or(row);
            return Err(CmdError::refused(format!("This tag is in row {first} already.")));
        }
        met
    }

    /// Set `field` of device `id` to `text`; what changed, or none when it has that already.
    pub(crate) fn field(
        &mut self, id: DeviceId, field: F, text: &str, unit: Option<&str>, comma_is_decimal: bool,
    ) -> Result<Option<FieldChange>, CmdError> {
        if text.chars().count() > MAX_CELL {
            return Err(CmdError::refused(format!("The cell has more than {MAX_CELL} characters.")));
        }
        let from = self.shown(id, field);
        let Some(device) = self.work.devices().get(&id).cloned() else { return Err(CmdError::NotFound(ecad_model::Noun::Device)) };
        let object = ObjectRef::Device(id);
        let typed = || Some(Some(text.to_string()));
        let after = match field {
            // A channel's fields are set on its slot; a cable's and a wire's are another list's.
            F::Tag
            | F::Node
            | F::Slot
            | F::PlcType
            | F::Channel
            | F::Signal
            | F::Range
            | F::Address
            | F::PlcVariable
            | F::SafeState
            | F::Type
            | F::Cores
            | F::Size
            | F::Length
            | F::Shield
            | F::FromLocation
            | F::ToLocation
            | F::Number
            | F::From
            | F::To
            | F::Colour
            | F::Amps
            | F::Resistance
            | F::OutsideDiameter
            | F::Weight
            | F::Copper
            | F::Datasheet => {
                return Ok(None);
            }
            F::Description => crate::properties::commands::devices::with_text(&device, ecad_model::TextField::Description, Some(text)).map(Some)?,
            F::Symbol => self.with_symbol(&device, text)?,
            F::Function | F::Location => {
                let a = if field == F::Function { Aspect::Function } else { Aspect::Location };
                let key = self.tag(a, text)?;
                Some(designations::with_device_key(&device, a, Some(&key), true))
            }
            F::Manufacturer | F::ManufacturerPartNo | F::Supplier | F::SupplierPartNo => {
                let part = match field {
                    F::Manufacturer => PartsetParams { manufacturer: typed(), ..PartsetParams::default() },
                    F::ManufacturerPartNo => PartsetParams { manufacturer_part_no: typed(), ..PartsetParams::default() },
                    F::Supplier => PartsetParams { supplier: typed(), ..PartsetParams::default() },
                    _ => PartsetParams { supplier_part_no: typed(), ..PartsetParams::default() },
                };
                Some(Device { main: planned_main(&self.work, id, &part)?.map(Box::new), ..device.clone() })
            }
            F::Rating => changed_to(crate::properties::commands::devices::rating_value(&self.work, object, "rating", Some(text))?),
            F::RatedPower | F::RatedVoltage | F::RatedCurrent => {
                let key = rating_key(field);
                if device.device_type.group().rating_field(key).is_none() {
                    return Err(CmdError::refused(match device.device_type {
                        DeviceType::General => "This needs the device's symbol, which is not set.".to_string(),
                        _ => format!("Its symbol has no {}.", field.label().to_lowercase()),
                    }));
                }
                let mut text = decimal(text, comma_is_decimal)?;
                if text.parse::<f64>().is_ok() {
                    match unit {
                        Some(unit) => text = format!("{text} {unit}"),
                        None if field == F::RatedPower => {
                            return Err(CmdError::refused(format!("Say whether {text} is W or kW, in the cell or in the heading.")));
                        }
                        None => {}
                    }
                }
                changed_to(crate::properties::commands::devices::rating_field_value(&self.work, object, &format!("rating.{key}"), Some(&text))?)
            }
        };
        let Some(after) = after.filter(|a| *a != device) else { return Ok(None) };
        self.set(id, after)?;
        Ok(Some(FieldChange { field, from, to: self.shown(id, field).unwrap_or_else(|| text.to_string()) }))
    }

    /// `field` of device `id` as a person reads it; none when it is blank.
    fn shown(&self, id: DeviceId, field: F) -> Option<String> {
        let d = self.work.devices().get(&id)?;
        let main = d.main.as_deref();
        let place = |a| {
            let key = designations::device_key(d, a)?;
            self.pending.designation_of(self.before, a, &key)
        };
        match field {
            F::Tag => d.tag_shown(),
            F::Node
            | F::Slot
            | F::PlcType
            | F::Channel
            | F::Signal
            | F::Range
            | F::Address
            | F::PlcVariable
            | F::SafeState
            | F::Type
            | F::Cores
            | F::Size
            | F::Length
            | F::Shield
            | F::FromLocation
            | F::ToLocation
            | F::Number
            | F::From
            | F::To
            | F::Colour
            | F::Amps
            | F::Resistance
            | F::OutsideDiameter
            | F::Weight
            | F::Copper
            | F::Datasheet => None,
            F::Description => d.description.as_ref().map(ToString::to_string),
            F::Symbol => d.definition.and_then(|x| self.work.definitions().get(&x)).map(|x| x.name.to_string()),
            F::Function => place(Aspect::Function),
            F::Location => place(Aspect::Location),
            F::Manufacturer => main.and_then(|m| m.manufacturer()).map(str::to_string),
            F::ManufacturerPartNo => main.and_then(|m| m.manufacturer_part_no()).map(str::to_string),
            F::Supplier => main.and_then(|m| m.supplier()).map(str::to_string),
            F::SupplierPartNo => main.and_then(|m| m.supplier_part_no()).map(str::to_string),
            F::Rating => crate::devices::ratings::line(&self.work, d),
            F::RatedPower | F::RatedVoltage | F::RatedCurrent => {
                d.device_type.group().rating_field(rating_key(field)).and_then(|f| (f.get)(&d.device_type))
            }
        }
    }

    /// The key of the location or function `text`, added to the project's list when it is not there.
    fn tag(&mut self, a: Aspect, text: &str) -> Result<String, CmdError> {
        let at = (a == Aspect::Location, text.to_string());
        if let Some(known) = self.tags.get(&at) {
            return known.clone();
        }
        let mut ops = Vec::new();
        let key = self.pending.store(self.before, self.ids, a, text, &mut ops);
        for op in ops {
            self.put(&op)?;
            self.first.push(op);
        }
        self.tags.insert(at, key.clone());
        key
    }

    /// `device` drawn with the symbol `text` names; none when it has a symbol already.
    ///
    /// # Errors
    /// No symbol has that name, or several have; one that does not make a device by itself.
    fn with_symbol(&mut self, device: &Device, text: &str) -> Result<Option<Device>, CmdError> {
        let named = match self.symbols.get(&text.trim().to_lowercase()) {
            Some(Some(n)) => *n,
            Some(None) => return Err(CmdError::refused("Several symbols have this name: choose one when it is placed.")),
            None => {
                // One of ISO's that the project's standard lacks is said by name.
                let gone = crate::symbols::catalogue::by_key(text).and_then(|s| crate::symbols::drawn::drawn(&self.work, s).err());
                return Err(gone.unwrap_or_else(|| CmdError::refused("No symbol has this name: choose one when it is placed.")));
            }
        };
        let has = device.definition.and_then(|d| self.work.definitions().get(&d));
        if let Some(has) = has {
            let same = match named {
                Named::Starter(s) => crate::symbols::catalogue::of_definition(has).is_some_and(|x| x.key == s.key),
                Named::Project(d) => self.work.definitions().get(&d).is_some_and(|x| x.name == has.name),
            };
            return if same { Ok(None) } else { Err(CmdError::refused(format!("It keeps the symbol it has, {}.", has.name))) };
        }
        if device.device_type != DeviceType::General {
            return Err(CmdError::refused("It keeps the type it has."));
        }
        let (definition, device_type) = match named {
            Named::Project(d) => (d, self.work.definitions().get(&d).map(|x| x.device_type.clone()).unwrap_or_default()),
            Named::Starter(s) => (self.starter(s)?, crate::devices::placing::declared(&self.work, s)),
        };
        Ok(Some(Device { definition: Some(definition), device_type, ..device.clone() }))
    }

    /// The import's ops: what the devices need, then each device whole.
    pub(crate) fn ops(self) -> Vec<Op> {
        let mut ops = self.first;
        for id in self.order {
            let Some(after) = self.work.devices().get(&id).cloned() else { continue };
            match self.before.devices().get(&id) {
                None => ops.push(Op::CreateDevice { id, device: after }),
                Some(before) if *before != after => ops.push(Op::ModifyDevice { id, before: before.clone(), after }),
                Some(_) => {}
            }
        }
        ops
    }
}

/// The device an op of one change leaves.
fn changed_to(op: Option<Op>) -> Option<Device> {
    match op {
        Some(Op::ModifyDevice { after, .. }) => Some(after),
        _ => None,
    }
}

/// The word of a rating field.
fn rating_key(field: F) -> &'static str {
    match field {
        F::RatedPower => "power",
        F::RatedVoltage => "voltage",
        _ => "current",
    }
}

/// Whether a device of type `t` can come from a device list: PLC hardware, strips, connectors and busbars are made by
/// their own commands.
fn listed(t: &DeviceType) -> bool {
    !matches!(t, DeviceType::PlcNode(_) | DeviceType::PlcSlot(_) | DeviceType::TerminalStrip(_) | DeviceType::Connector(_) | DeviceType::Busbar(_))
}

/// Every symbol the project draws by its key and by its name in each language, lower case; none for a name several have.
fn symbols(doc: &Document) -> HashMap<String, Option<Named>> {
    let mut out: HashMap<String, Option<Named>> = HashMap::new();
    let mut names: Vec<(String, Named)> = Vec::new();
    for s in crate::symbols::catalogue::STARTERS.iter().filter(|s| s.goes_on_a_page()) {
        let Ok(d) = crate::symbols::drawn::drawn(doc, s) else { continue };
        if !listed(&d.device_type) {
            continue;
        }
        let mut of: Vec<String> = [Language::English, Language::German, Language::French].map(|l| l.say(s.name).to_lowercase()).to_vec();
        of.push(d.name.to_lowercase());
        of.push(s.key.to_string().to_lowercase());
        of.sort();
        of.dedup();
        names.extend(of.into_iter().map(|n| (n, Named::Starter(s))));
    }
    for v in crate::symbols::project::project_symbols(doc)
        .into_iter()
        .filter(|v| crate::symbols::catalogue::of_definition(v.def).is_none() && listed(&v.def.device_type))
    {
        let mut of = vec![v.def.name.to_string().to_lowercase()];
        of.extend(v.key().map(str::to_lowercase));
        of.sort();
        of.dedup();
        names.extend(of.into_iter().map(|n| (n, Named::Project(v.id))));
    }
    for (name, named) in names {
        out.entry(name).and_modify(|n| *n = None).or_insert(Some(named));
    }
    out
}
