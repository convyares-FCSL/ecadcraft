//! A part taken from a library: the project's own copy of it, and what a device of it goes by.
//!
//! # Semantics
//! - The project has one copy of each part that its devices name ([`KeptPart`]), with the library it came from. Taking the part again, from a
//!   newer library too, takes what the project has.
//! - **A device gets the part's values in its own fields**, so everything that reads a device reads them there. A field that is blank, is as
//!   its symbol gives it or is as the part before said takes the part's; **any other was typed by a person, and stays** ([`settled`]).
//! - **Blank is as the part says:** clearing a field that the part gives puts the part's there again ([`says`]).
//! - With another number, what the part before gave goes too. How many are bought stays, and so does what the device is for.
//! - The terminals of the part name the points of the device by the key of the point on the symbol, and say where each is on the front
//!   ([`follow`]); those drawn later too. A contact has its numbers from the part's contacts.
//! - A copy goes with the last device that names it, unless it was edited in the project.
//! - What can't be taken is said ([`Taken::left`]) and never guessed.
//!
//! Excluded: which libraries a computer has and finding a part in them (`ecad-engine`), and the symbol a part is placed by.

use std::collections::{BTreeMap, BTreeSet};

use ecad_library::contents::{Header, Part, PartTerminal};
use ecad_model::geometry::point::PointKey;
use ecad_model::geometry::units::{Mm, number_text};
use ecad_model::naming::prefix::SymbolId;
use ecad_model::naming::text::Text;
use ecad_model::objects::devices::{DeviceGroup, FieldSource, RATING_OF_PREFIX, RatingField};
use ecad_model::objects::kept_part::{KeptPart, PartPoint, part_ref};
use ecad_model::objects::loose_part::{ItemUnit, Qty};
use ecad_model::objects::panel::{CutOutShape, Datasheet, DeviceSize};
use ecad_model::objects::parts::{Accessory, MAX_ACCESSORIES, PartLine};
use ecad_model::objects::styles::StyleBody;
use ecad_model::{
    ConnectionPoint, ConnectionPointId, Device, DeviceId, DeviceType, Document, Library, LibraryId, Op, StyleCatalogue, StyleLayer, StyleRecord,
    StyleRef, Subject, Word,
};

use crate::checks::Sentence;
use crate::devices::tags::tag_words;
use crate::devices::traits::DeviceKind as _;
use crate::error::CmdError;

/// A part as a library says it, ready for a project.
#[derive(Debug, Clone, PartialEq)]
pub struct Offered {
    /// Its place in the `part` catalogue.
    pub id: StyleRef,
    pub record: StyleRecord,
    /// What the library says of it that a project can't take, in words.
    pub left: Vec<Sentence>,
}

impl Offered {
    /// What it says; `None` is not reachable.
    #[must_use]
    pub fn part(&self) -> Option<&KeptPart> {
        self.record.body.part()
    }
}

/// `part` of `library` with its `terminals`, drawn by `symbol`, as a project keeps it.
///
/// # Errors
/// It has no number, or can't be kept.
pub fn offered(library: LibraryId, part: &Part, terminals: &[PartTerminal], symbol: Option<SymbolId>) -> Result<Offered, CmdError> {
    let bad = |why: &str| CmdError::refused(format!("The part can't be taken into a project: {why}."));
    let number = part.line.manufacturer_part_no().ok_or_else(|| bad("it has no number"))?;
    let mut left = Vec::new();
    let mut line = PartLine { manufacturer_part_no: None, ..part.line.clone() };
    if let Some(text) = &part.contacts {
        match crate::references::devices::parse::parse_set(text) {
            Ok(set) => line.contacts = set,
            Err(_) => left.push(Sentence::new("Its contacts, {contacts}, can't be read.").with("contacts", text.clone())),
        }
    }
    let size = part.width.zip(part.height).map(|(w, h)| DeviceSize::new(w.0, h.0, part.depth.map(|d| d.0)));
    if size.is_none() && [part.width, part.height, part.depth].iter().any(Option::is_some) {
        left.push(Sentence::new("The library does not say both its width and its height, so its size stays blank."));
    }
    let mut points = Vec::new();
    for t in terminals {
        if let Some(channel) = &t.channel {
            left.push(
                Sentence::new("Terminal {terminal} is PLC channel {channel}, which is not taken yet.")
                    .with("terminal", t.terminal.clone())
                    .with("channel", channel.clone()),
            );
            continue;
        }
        let point = t.point.as_deref().map(PointKey::parse).transpose().map_err(|e| bad(&e.to_string()))?;
        points.push(PartPoint { label: crate::devices::point_label(&t.terminal)?, point, seat: t.seat });
    }
    let kept = KeptPart {
        line,
        device_type: part.device_type.clone(),
        symbol,
        datasheet: Datasheet { size, ..part.datasheet.clone() },
        comes_with: part.comes_with.iter().map(|w| w.number.clone()).collect(),
        points,
    };
    if let Some(why) = kept.problem() {
        return Err(bad(&why));
    }
    let record = StyleRecord::new(number, StyleBody::Part(Box::new(kept)));
    let record = super::style_from(library, number, record).ok_or_else(|| bad("its number can't be used"))?;
    Ok(Offered { id: part_ref(part.line.manufacturer(), number), record, left })
}

/// The edit that gives a device a part.
#[derive(Debug, Clone, PartialEq)]
pub struct Taken {
    pub ops: Vec<Op>,
    /// What of the part the device did not take, in words.
    pub left: Vec<Sentence>,
}

/// Gives device `c` the part `of`, which is the project's already or comes from the library with the header `from`: the copy, all that the
/// device goes by, and the accessories `with`, each that it has not yet.
///
/// # Errors
/// No such device, one that has no part of its own, or parts that bring more contacts than a device has.
pub fn taking(doc: &Document, c: DeviceId, of: &Offered, from: Option<&Header>, with: &[Accessory]) -> Result<Taken, CmdError> {
    let before = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
    crate::reports::commands::parts::node_takes_no_part(doc, c)?;
    let held = doc.styles().get(&StyleCatalogue::Part).and_then(|all| all.get(&of.id));
    let record = held.unwrap_or(&of.record);
    let part = record.body.part().ok_or(CmdError::NotFound(ecad_model::Noun::Object))?;
    let mut ops = Vec::new();
    if held.is_none() {
        if let Some((h, library)) = from.and_then(|h| Some((h, picked_from(h)?))).filter(|(h, _)| !doc.libraries().contains_key(&h.id)) {
            ops.push(Op::SetLibrary { id: h.id, before: None, after: Some(Box::new(library)) });
        }
        ops.push(Op::SetStyle {
            layer: StyleLayer::Project,
            catalogue: StyleCatalogue::Part,
            id: of.id.clone(),
            before: None,
            after: Some(record.clone()),
        });
    }
    let mut left = of.left.clone();
    let mut named = before.clone();
    let main = named.main.get_or_insert_with(Box::default);
    main.manufacturer = part.line.manufacturer.clone().or_else(|| main.manufacturer.take());
    main.manufacturer_part_no = Some(Text::new(record.name_str()).map_err(|e| CmdError::refused(e.to_string()))?);
    let same = |a: &PartLine, maker: Option<&str>, no: &str| {
        let low = |t: Option<&str>| t.unwrap_or_default().trim().to_lowercase();
        low(a.manufacturer_part_no()) == low(Some(no)) && low(a.manufacturer()) == low(maker)
    };
    let was = doc.kept_part_of(before).filter(|(id, ..)| **id != of.id).map(|(_, _, p)| p);
    if let Some(was) = was {
        // What came with the part before goes with it, unless it goes with the new one too.
        named.accessories.retain(|a| !was.comes_with.iter().any(|n| same(&a.line, was.line.manufacturer(), n.as_str())));
    }
    if was.is_some() || (before.main.is_some() && before.manufacturer_part_no().is_some_and(|n| !n.eq_ignore_ascii_case(record.name_str()))) {
        let stay: Vec<String> = named.accessories.iter().map(|a| a.line.named()).collect();
        if !stay.is_empty() {
            left.push(Sentence::new("The accessories {list} stay: see that they fit the new part.").with("list", stay.join(", ")));
        }
    }
    for a in with {
        let no = a.line.manufacturer_part_no().unwrap_or_default();
        if !named.accessories.iter().any(|has| same(&has.line, a.line.manufacturer(), no)) {
            named.accessories.push(a.clone());
        }
    }
    if named.accessories.len() > MAX_ACCESSORIES {
        return Err(CmdError::refused(format!("A device has at most {MAX_ACCESSORIES} accessories.")));
    }
    let after = settled(doc, c, before, named, Some(part), &mut left);
    crate::references::devices::parse::parts_fit(&after, &tag_words(doc, c))?;
    if after != *before {
        ops.push(Op::ModifyDevice { id: c, before: before.clone(), after });
    }
    Ok(Taken { ops, left })
}

/// `part` of a library as an accessory of a device, `count` of it.
///
/// # Errors
/// Its contacts can't be read.
pub fn accessory(part: &Part, count: u16) -> Result<Accessory, CmdError> {
    let contacts = part.contacts.as_deref().map(crate::references::devices::parse::parse_set).transpose()?.unwrap_or_default();
    let line = PartLine { qty: Qty::parse(&count.to_string()), unit: Some(part.line.unit.unwrap_or_default()), contacts, ..part.line.clone() };
    Ok(Accessory { part_type: part.part_type.clone(), ..Accessory::of(line) })
}

/// The library of `h` in a project that only picks from it.
pub(super) fn picked_from(h: &Header) -> Option<Library> {
    Some(Library {
        name: h.name.parse().ok()?,
        short: Text::new(&h.short).ok(),
        version: Text::new(&h.version.to_string()).ok(),
        stands_on: h.stands_on,
        off: BTreeSet::default(),
        copy: None,
    })
}

/// `after`, which is device `c` with another main part than `before` has, with the values of the part that the project keeps of it: what
/// the part before gave goes, and the part's comes. As it is when both are the same part, or the project keeps neither.
#[must_use]
pub fn renumbered(doc: &Document, c: DeviceId, before: &Device, after: Device) -> Device {
    let (was, is) = (doc.kept_part_of(before), doc.kept_part_of(&after));
    if was.map(|w| w.0) == is.map(|i| i.0) {
        return after;
    }
    let part = is.map(|(_, _, p)| p);
    settled(doc, c, before, after, part, &mut Vec::new())
}

/// Puts `is` in `own`, where that is blank, is what the part before said (`was`) or is what its symbol gives (`drawn`).
fn give<T: PartialEq + Clone>(own: &mut Option<T>, was: Option<&T>, drawn: Option<&T>, is: Option<&T>) {
    match own.as_ref() {
        None => *own = is.cloned(),
        Some(o) if Some(o) == was || Some(o) == drawn => *own = is.or(drawn).cloned(),
        Some(_) => {}
    }
}

/// `after`, which names its part already, with the values of `is`; `left` is told what it can't take.
fn settled(doc: &Document, c: DeviceId, before: &Device, mut after: Device, is: Option<&KeptPart>, left: &mut Vec<Sentence>) -> Device {
    let was = doc.kept_part_of(before).map(|(_, _, p)| p);
    let drawn = after.definition.and_then(|d| doc.definitions().get(&d)).map(|d| &d.device_type);
    rated(&mut after, was, drawn, is, left);
    let (own, blank) = (&mut *after.datasheet, Datasheet::default());
    let (was_sheet, is_sheet) = (was.map_or(&blank, |p| &p.datasheet), is.map_or(&blank, |p| &p.datasheet));
    macro_rules! give_each {
        ($($($field:ident).+),*) => { $(give(&mut own.$($field).+, was_sheet.$($field).+.as_ref(), None, is_sheet.$($field).+.as_ref());)* };
    }
    give_each!(size, mounting, rail_at, cut_out, behind, power.heat_loss, power.current_drawn, power.inrush, power.boost);
    if matches!(after.device_type, DeviceType::TerminalStrip(_)) {
        give(&mut own.pitch, was_sheet.pitch.as_ref(), None, is_sheet.pitch.as_ref());
    }
    let mut line = bought(before, after.main.take().map(|m| *m).unwrap_or_default(), was, is);
    // The contacts that its symbol gives make room for the part's.
    let drawn_contacts = drawn.and_then(|t| t.as_contacts()).map(|x| x.contacts().clone()).unwrap_or_default();
    match after.device_type.as_contacts_mut() {
        None if !line.contacts.is_empty() => {
            left.push(
                Sentence::new("{device} has no contacts, so the part's {contacts} are not taken.")
                    .with("device", tag_words(doc, c))
                    .with("contacts", line.contacts.to_string()),
            );
            line.contacts = Default::default();
        }
        None => {}
        Some(x) if !line.contacts.is_empty() => {
            if *x.contacts_mut() == drawn_contacts {
                *x.contacts_mut() = Default::default();
            }
        }
        Some(x) => {
            if x.contacts_mut().is_empty() && was.is_some_and(|w| !w.line.contacts.is_empty()) {
                *x.contacts_mut() = drawn_contacts;
            }
        }
    }
    after.main = (!line.is_blank()).then(|| Box::new(line));
    after
}

/// The ratings of `after`: its kind too, where the device is of none yet.
fn rated(after: &mut Device, was: Option<&KeptPart>, drawn: Option<&DeviceType>, is: Option<&KeptPart>, left: &mut Vec<Sentence>) {
    let (was, is) = (was.and_then(|p| p.device_type.as_ref()), is.and_then(|p| p.device_type.as_ref()));
    let plain = DeviceType::General;
    // A device that had its whole kind from the part before.
    if drawn.unwrap_or(&plain).group() == DeviceGroup::General && was == Some(&after.device_type) {
        after.device_type = drawn.cloned().unwrap_or_default();
    }
    if after.device_type.group() == DeviceGroup::General {
        if let Some(t) = is {
            after.device_type = t.clone();
        }
        return;
    }
    let group = after.device_type.group();
    let of_group = |t: Option<&DeviceType>| t.filter(|t| t.group() == group).cloned();
    if let Some(t) = is.filter(|t| t.group() != group) {
        let (own, part) = (group.label().to_lowercase(), t.group().label().to_lowercase());
        left.push(
            Sentence::new("The part is a {part} and the device is drawn as a {device}, so its ratings are not taken.")
                .with("part", part)
                .with("device", own),
        );
    }
    let (was, drawn, is) = (of_group(was), of_group(drawn), of_group(is));
    for f in group.rating_fields().iter().filter(|f| f.source != FieldSource::Kind) {
        let says = |t: &Option<DeviceType>| t.as_ref().and_then(|t| (f.get)(t));
        let now = (f.get)(&after.device_type);
        let mut own = now.clone();
        give(&mut own, says(&was).as_ref(), says(&drawn).as_ref(), says(&is).as_ref());
        if own == now {
            continue;
        }
        let mut next = after.device_type.clone();
        match (f.set)(&mut next, own.as_deref()) {
            Ok(()) if next.problem().is_none() || after.device_type.problem().is_some() => after.device_type = next,
            _ => left.push(not_taken(f, own.as_deref().unwrap_or_default())),
        }
    }
}

fn not_taken(f: &RatingField, value: &str) -> Sentence {
    Sentence::new("{field}, {value} on the part, is nothing that a device drawn so has.").with("field", f.label).with("value", value.to_string())
}

/// What is bought for a device that had `before`'s part and has the numbers of `own` now: the part's own line, under what a person typed
/// for the same number.
fn bought(before: &Device, own: PartLine, was: Option<&KeptPart>, is: Option<&KeptPart>) -> PartLine {
    let number = |l: Option<&PartLine>| l.and_then(PartLine::manufacturer_part_no).map(|n| n.trim().to_lowercase());
    let same_number = number(before.main.as_deref()) == number(Some(&own)) || number(before.main.as_deref()).is_none();
    // What came with the part before is its, and goes with it.
    let mut line = match was {
        None if same_number => own,
        _ => {
            let blank = PartLine::default();
            let gave = was.map_or(&blank, |p| &p.line);
            let typed_over = |k: &str| was.is_some() && is.is_none() && own.text(k) != gave.text(k);
            let mut line =
                PartLine { manufacturer: own.manufacturer.clone(), manufacturer_part_no: own.manufacturer_part_no.clone(), ..blank.clone() };
            macro_rules! keep {
                ($($field:ident: $key:literal),*) => { $(if typed_over($key) { line.$field = own.$field.clone(); })* };
            }
            keep!(supplier: "supplier", supplier_part_no: "supplier_part_no", description: "description", datasheet: "datasheet", link: "link",
                pack_size: "pack_size", on_bom: "on_bom", stock_length: "stock_length", contacts: "contacts", wire_sizes: "wire_sizes");
            line.qty = own.qty;
            line.unit = own.unit;
            line.behaviour = own.behaviour.clone().filter(|_| is.is_none());
            line
        }
    };
    if let Some(p) = is {
        let named = PartLine { manufacturer_part_no: line.manufacturer_part_no.clone(), ..p.line.clone() };
        line = line.over(&named);
        line.qty.get_or_insert(Qty::ONE);
        line.unit.get_or_insert(ItemUnit::Each);
    }
    line
}

/// The `setprop` keys of a datasheet value that a library says of a part.
const SHEET_KEYS: [&str; 10] = ["size", "mounting", "rail_at", "cut_out", "behind", "pitch", "heat_loss", "current_drawn", "inrush", "boost"];
/// The `setprop` keys of a part's line that a library says, but for its manufacturer and its number, which name it.
const LINE_KEYS: [&str; 4] = ["supplier", "supplier_part_no", "datasheet", "link"];

/// The value of `key` in `sheet`, as it is typed.
fn sheet_text(sheet: &Datasheet, key: &str) -> Option<String> {
    let mm = |v: Option<Mm>| v.map(|v| number_text(v.0, ""));
    let amps = |v: Option<ecad_model::geometry::units::Amps>| v.map(|v| number_text(v.0, ""));
    match key {
        "size" => sheet.size.map(|s| s.typed()),
        "mounting" => sheet.mounting.map(|m| m.word().to_string()),
        "rail_at" => mm(sheet.rail_at),
        "cut_out" => sheet.cut_out.map(|c| match c {
            CutOutShape::Rect { width, height } => format!("{}x{}", number_text(width.0, ""), number_text(height.0, "")),
            CutOutShape::Round { diameter } => number_text(diameter.0, ""),
        }),
        "behind" => mm(sheet.behind),
        "pitch" => mm(sheet.pitch),
        "heat_loss" => sheet.power.heat_loss.map(|w| number_text(w.0, "")),
        "current_drawn" => amps(sheet.power.current_drawn),
        "inrush" => amps(sheet.power.inrush),
        "boost" => amps(sheet.power.boost),
        _ => None,
    }
}

/// The value of `setprop`'s key `key` in the three that a part and a device both have.
fn value_of(key: &str, line: &PartLine, device_type: Option<&DeviceType>, sheet: &Datasheet) -> Option<String> {
    if let Some(word) = key.strip_prefix(RATING_OF_PREFIX) {
        let t = device_type?;
        return t.group().rating_field(word).filter(|f| f.source != FieldSource::Kind).and_then(|f| (f.get)(t));
    }
    if LINE_KEYS.contains(&key) { line.text(key) } else { sheet_text(sheet, key) }
}

/// What the part of device `c` says for `setprop`'s key `key`, as it is typed; `None` when it says nothing, or the project keeps no copy of it.
#[must_use]
pub fn says(doc: &Document, c: DeviceId, key: &str) -> Option<String> {
    let d = doc.devices().get(&c)?;
    let (_, _, part) = doc.kept_part_of(d)?;
    let kind = part.device_type.as_ref().filter(|t| t.group() == d.device_type.group());
    value_of(key, &part.line, kind, &part.datasheet)
}

/// `after`, which is a device with its rating cleared, with each rating that its part says.
#[must_use]
pub(crate) fn rated_as_its_part(doc: &Document, mut after: Device) -> Device {
    let Some(is) = doc.kept_part_of(&after).and_then(|(_, _, p)| p.device_type.clone()).filter(|t| t.group() == after.device_type.group()) else {
        return after;
    };
    for f in is.group().rating_fields().iter().filter(|f| f.source != FieldSource::Kind) {
        if (f.get)(&after.device_type).is_some() {
            continue;
        }
        let mut next = after.device_type.clone();
        if (f.set)(&mut next, (f.get)(&is).as_deref()).is_ok() && next.problem().is_none() {
            after.device_type = next;
        }
    }
    after
}

/// Whether a device that is a `device` can have a part that is a `part`: both are of one kind (a coil is no push button, and a breaker no fuse),
/// and no rating that both say differs. A device of no kind yet can have any.
#[must_use]
pub fn can_be(part: &DeviceType, device: &DeviceType) -> bool {
    use std::mem::discriminant;
    let one_kind = match (part, device) {
        (_, DeviceType::General) => return true,
        (DeviceType::Switching(a), DeviceType::Switching(b)) => a.operator_kind() == b.operator_kind(),
        (DeviceType::Protection(a), DeviceType::Protection(b)) => discriminant(a) == discriminant(b),
        (DeviceType::PowerSupply(a), DeviceType::PowerSupply(b)) => discriminant(a) == discriminant(b),
        _ => part.group() == device.group(),
    };
    let differs = |f: &RatingField| f.source != FieldSource::Kind && matches!(((f.get)(part), (f.get)(device)), (Some(a), Some(b)) if a != b);
    one_kind && !part.group().rating_fields().iter().any(differs)
}

/// What `d` is, without the ratings that came with the part it has: what another part of it has to fit.
#[must_use]
pub fn without_its_part(doc: &Document, d: &Device) -> DeviceType {
    let mut own = d.device_type.clone();
    let Some(is) = doc.kept_part_of(d).and_then(|(_, _, p)| p.device_type.as_ref()).filter(|t| t.group() == own.group()) else { return own };
    for f in is.group().rating_fields().iter().filter(|f| f.source != FieldSource::Kind) {
        let mut next = own.clone();
        if (f.get)(&own) == (f.get)(is) && (f.set)(&mut next, None).is_ok() && next.problem().is_none() {
            own = next;
        }
    }
    own
}

/// A value of a device that is not what its part says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Differs {
    /// `setprop`'s key for it.
    pub key: String,
    /// As it is shown (an English key).
    pub label: &'static str,
    pub typed: String,
    pub part: String,
}

/// The values of device `c` that were typed and are not what its part says, in the order a device shows them. None for a device whose part
/// came from no library, and none for what either leaves blank.
#[must_use]
pub fn differs(doc: &Document, c: DeviceId) -> Vec<Differs> {
    let Some(d) = doc.devices().get(&c) else { return Vec::new() };
    let Some((_, _, part)) = doc.kept_part_of(d) else { return Vec::new() };
    let kind = part.device_type.as_ref().filter(|t| t.group() == d.device_type.group());
    let blank = PartLine::default();
    let main = d.main.as_deref().unwrap_or(&blank);
    let ratings = d.device_type.rating_fields().map(|f| (format!("{RATING_OF_PREFIX}{}", f.word), f.label));
    let others = SHEET_KEYS.iter().chain(&LINE_KEYS).map(|k| ((*k).to_string(), label(k)));
    let one = |(key, label): (String, &'static str)| {
        let typed = value_of(&key, main, Some(&d.device_type), &d.datasheet)?;
        let part = value_of(&key, &part.line, kind, &part.datasheet)?;
        (typed != part).then_some(Differs { key, label, typed, part })
    };
    let mut out: Vec<Differs> = ratings.chain(others).filter_map(one).collect();
    // A list of contacts typed on the device, over the part's.
    let typed = d.device_type.as_contacts().map(|x| x.contacts()).filter(|x| !x.is_empty());
    if let Some((typed, part)) = typed.zip(d.part_contacts().ok()).filter(|(a, b)| !b.is_empty() && *a != b) {
        out.push(Differs { key: "contacts".into(), label: ecad_model::objects::parts::CONTACTS, typed: typed.to_string(), part: part.to_string() });
    }
    out
}

/// What the value of `key` is called.
fn label(key: &str) -> &'static str {
    match key {
        "size" => "Size",
        "mounting" => "Mounting",
        "rail_at" => "Rail above lower edge",
        "cut_out" => "Cut-out",
        "behind" => "Depth behind",
        "pitch" => "Pitch",
        "heat_loss" => "Heat loss",
        "current_drawn" => "Current drawn",
        "inrush" => "Inrush",
        "boost" => "Boost",
        "supplier" => "Supplier",
        "supplier_part_no" => "Supplier Part No",
        "datasheet" => ecad_model::objects::parts::DATASHEET,
        _ => ecad_model::objects::parts::LINK,
    }
}

// ---------------------------------------------------------------- the pass

/// The ops that bring the project's copies and the points of its devices in step with the parts that `ops`, which are done on `doc`, gave or
/// took: each point is named as its part has it, and a copy that no device names any longer goes.
pub(crate) fn follow(doc: &Document, ops: &[Op]) -> Vec<Op> {
    if doc.styles().get(&StyleCatalogue::Part).is_none_or(BTreeMap::is_empty) {
        return Vec::new();
    }
    let mut numbers: BTreeSet<String> = BTreeSet::new();
    // The devices whose part is another one, with what it was; and the points that are new.
    let mut changed: BTreeMap<DeviceId, Option<&KeptPart>> = BTreeMap::new();
    let mut made: Vec<(DeviceId, ConnectionPointId)> = Vec::new();
    for op in ops {
        match op {
            Op::CreateDevice { device, .. } | Op::DeleteDevice { device, .. } => numbers.extend(device.manufacturer_part_no().map(str::to_string)),
            Op::ModifyDevice { id, before, after } if before.main != after.main => {
                let (was, is) = (doc.kept_part_of(before), doc.kept_part_of(after));
                if was.map(|w| w.0) != is.map(|i| i.0) {
                    numbers.extend([before, after].into_iter().filter_map(|d| d.manufacturer_part_no().map(str::to_string)));
                    changed.entry(*id).or_insert(was.map(|w| w.2));
                }
            }
            Op::SetStyle { catalogue: StyleCatalogue::Part, before, after, .. } => {
                numbers.extend([before, after].into_iter().flatten().map(|r| r.name_str().to_string()));
            }
            Op::AddConnectionPoint { id, connection_point } => made.extend(connection_point.device().map(|d| (d, *id))),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for (c, was) in &changed {
        let points: Vec<ConnectionPointId> = doc.connection_points_of(*c).map(|(id, _)| id).collect();
        named(doc, *c, *was, &points, &mut out);
    }
    for (c, id) in made.into_iter().filter(|(c, _)| !changed.contains_key(c)) {
        named(doc, c, None, &[id], &mut out);
    }
    for (id, record) in numbers.iter().flat_map(|n| doc.kept_parts_numbered(n)) {
        let used = |c: DeviceId| doc.devices().get(&c).and_then(|d| doc.kept_part_of(d)).is_some_and(|(x, ..)| x == id);
        if !doc.devices_with_part(record.name_str()).any(used) && super::style_edited(record) == Some(false) {
            let op = Op::SetStyle {
                layer: StyleLayer::Project,
                catalogue: StyleCatalogue::Part,
                id: id.clone(),
                before: Some(record.clone()),
                after: None,
            };
            if !out.contains(&op) {
                out.push(op);
            }
        }
    }
    out
}

/// The ops that name `points` of device `c` as its part does, and say where each is on its front; `was` is the part it had. A name or a place
/// that a person gave stays.
fn named(doc: &Document, c: DeviceId, was: Option<&KeptPart>, points: &[ConnectionPointId], out: &mut Vec<Op>) {
    let is = doc.devices().get(&c).and_then(|d| doc.kept_part_of(d)).map(|(_, _, p)| p);
    if was.or(is).is_none() {
        return;
    }
    // Every name that goes is let go before one takes its place.
    let (mut off, mut on) = (Vec::new(), Vec::new());
    for id in points {
        let Some(x) = doc.connection_points().get(id) else { continue };
        let label = x.label.as_ref().map(|l| l.as_str());
        let of = |p: Option<&KeptPart>| p.and_then(|p| p.point_of(x.key.as_ref(), label)).cloned();
        let (was, is) = (of(was), of(is));
        let drawn = drawn_label(doc, c, x);
        let mut after = ConnectionPoint { ..x.clone() };
        give(&mut after.seat, was.as_ref().and_then(|p| p.seat.as_ref()), None, is.as_ref().and_then(|p| p.seat.as_ref()));
        if x.key.as_ref().is_some_and(|k| k.as_def().is_some()) {
            give(&mut after.label, was.as_ref().map(|p| &p.label), drawn.as_ref(), is.as_ref().map(|p| &p.label));
        }
        if after == *x {
            continue;
        }
        if after.label == x.label {
            out.push(Op::ModifyConnectionPoint { id: *id, before: x.clone(), after });
        } else {
            off.push(Op::RemoveConnectionPoint { id: *id, connection_point: x.clone() });
            on.push(Op::AddConnectionPoint { id: *id, connection_point: after });
        }
    }
    out.extend(off);
    out.extend(on);
}

/// The label that the symbol of device `c` has at point `x`.
fn drawn_label(doc: &Document, c: DeviceId, x: &ConnectionPoint) -> Option<ecad_model::PointLabel> {
    let key = x.key.as_ref()?;
    let own = doc.devices().get(&c).and_then(|d| d.definition).and_then(|d| doc.definitions().get(&d));
    let placed = doc.representations_of(Subject::Device(c)).filter_map(|(_, r)| doc.rep_definition(r));
    let of = own.into_iter().chain(placed).find_map(|d| d.connection_points.iter().find(|p| p.key == *key));
    of.map(|p| p.label.clone().or_else(|| crate::devices::point_label(&key.to_string()).ok())).unwrap_or_default()
}

/// The terminals of `part` that link to nothing of device `c`: no point of its symbols and none of its contacts.
#[must_use]
pub fn not_linked<'p>(doc: &Document, c: DeviceId, part: &'p KeptPart) -> Vec<&'p PartPoint> {
    let contacts = part.line.contacts.to_string();
    let in_contacts = |label: &str| contacts.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.')).any(|w| w == label);
    let drawn = |p: &PartPoint| {
        doc.connection_points_of(c).any(|(_, x)| p.point.as_ref().map_or(x.label == Some(p.label.clone()), |k| x.key.as_ref() == Some(k)))
    };
    part.points.iter().filter(|p| !(p.point.is_none() && in_contacts(p.label.as_str())) && !drawn(p)).collect()
}
