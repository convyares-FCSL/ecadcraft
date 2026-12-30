//! A device's accessories ([`ecad_model::objects::parts::Accessory`]) and the part-line rules.
//!
//! The rules for adding, editing and removing part lines (`partline`, `setprop part.<n>.<field>`, `partfield`) are
//! written over a line's fields by number (`part.<n>.<field>`). Those numbered keys are never stored: the commands
//! run on the document with the accessories of the devices they are about written out as them ([`keyed`]), and
//! what they would set is read back into typed accessories, one `ModifyDevice` per device ([`fold`]). Line `n` is
//! the device's `n`th accessory.

use std::collections::BTreeMap;

use ecad_model::objects::parts::{Accessory, Half, PartLine, SubName};
use ecad_model::{DeviceId, Document, ObjectRef, Op, Properties};

use crate::error::CmdError;
use crate::reports::bom::{Field, PART_PREFIX, lines, part_key};

fn text<const N: usize>(v: Option<&str>) -> Result<Option<ecad_model::naming::text::Text<N>>, CmdError> {
    v.map(str::trim)
        .filter(|v| !v.is_empty())
        .map(|v| {
            ecad_model::naming::text::Text::new(v)
                .map_err(|e| CmdError::refused(format!("A part line's text is refused ({e}): one line of at most {N} characters.")))
        })
        .transpose()
}

/// `accessories` as numbered part-line keys (line `n` is the `n`th).
pub fn as_keys(accessories: &[Accessory]) -> Properties {
    let mut out = Properties::new();
    for (i, a) in accessories.iter().enumerate() {
        let Ok(n) = u8::try_from(i + 1) else { break };
        let mut put = |f: Field, v: Option<String>| {
            if let Some(v) = v {
                out.insert(part_key(n, f), v);
            }
        };
        let l = &a.line;
        put(Field::ManufacturerPartNo, l.manufacturer_part_no().map(str::to_string));
        put(Field::Manufacturer, l.manufacturer().map(str::to_string));
        put(Field::Supplier, l.supplier().map(str::to_string));
        put(Field::SupplierPartNo, l.supplier_part_no().map(str::to_string));
        put(Field::Datasheet, l.datasheet().map(str::to_string));
        put(Field::Link, l.link().map(str::to_string));
        put(Field::Description, l.description.as_ref().map(ToString::to_string));
        put(Field::Type, a.part_type.as_ref().map(ToString::to_string));
        put(Field::PackSize, (!l.pack_size.is_empty()).then(|| l.pack_size.to_string()));
        put(Field::Qty, l.qty.map(|q| q.to_string()));
        put(Field::Unit, l.unit.map(|u| ecad_model::Word::word(u).to_string()));
        put(Field::OnBom, l.on_bom.map(|t| ecad_model::Word::word(t).to_string()));
        put(Field::StockLength, l.stock_length.map(|q| q.to_string()));
        put(Field::Contacts, (!l.contacts.is_empty()).then(|| l.contacts.to_string()));
        put(Field::WireSizes, l.text("wire_sizes"));
        put(Field::Kit, a.kit.as_ref().map(ToString::to_string));
        // The sub-items in their short form (`1, 5-6`).
        let subs: Vec<String> = a.applies_to.iter().map(ToString::to_string).collect();
        put(Field::For, (!subs.is_empty()).then(|| crate::reports::bom::names_words(&subs)));
        put(Field::Half, a.half.map(|h| ecad_model::Word::word(h).to_string()));
    }
    out
}

/// The accessories numbered part-line keys `props` hold, in line order (a gap closes up).
///
/// # Errors
/// A key or value the part-line rules do not read.
pub(crate) fn from_keys(props: &Properties) -> Result<Vec<Accessory>, CmdError> {
    let (ls, bad) = lines(props);
    if let Some(k) = bad.first() {
        return Err(CmdError::refused(format!("The part line value of {k} does not read.")));
    }
    let given = |n: u8, f: Field| props.contains_key(&part_key(n, f));
    ls.into_iter()
        .map(|l| {
            let line = PartLine {
                manufacturer: text(l.manufacturer.as_deref())?,
                manufacturer_part_no: text(l.manufacturer_part_no.as_deref())?,
                supplier: text(l.supplier.as_deref())?,
                supplier_part_no: text(l.supplier_part_no.as_deref())?,
                description: text(l.description.as_deref())?,
                datasheet: l.datasheet,
                link: l.link,
                qty: given(l.n, Field::Qty).then_some(ecad_model::objects::loose_part::Qty(l.qty.0)),
                unit: given(l.n, Field::Unit).then_some(if l.metres {
                    ecad_model::objects::loose_part::ItemUnit::Metres
                } else {
                    ecad_model::objects::loose_part::ItemUnit::Each
                }),
                pack_size: l.pack_size,
                on_bom: l.on_bom,
                stock_length: l.stock_length.map(|q| ecad_model::objects::loose_part::Qty(q.0)),
                contacts: l.contacts,
                wire_sizes: l.wire_sizes,
                behaviour: None,
            };
            let applies_to = l
                .subs
                .iter()
                .map(|s| SubName::new(s).map_err(|e| CmdError::refused(format!("{s:?} is no sub-item name ({e})"))))
                .collect::<Result<_, _>>()?;
            let half = l.half.map(|s| if s == crate::symbols::Side::Plug { Half::Plug } else { Half::Socket });
            Ok(Accessory { line, part_type: l.part_type, kit: text(l.kit.as_deref())?, applies_to, half })
        })
        .collect()
}

/// The part lines of device `c` as the rules read them: its accessories as numbered keys, with its own other
/// properties.
pub fn line_props(doc: &Document, c: DeviceId) -> Properties {
    doc.devices()
        .get(&c)
        .map(|d| {
            let mut p = d.properties.clone();
            p.extend(as_keys(&d.accessories));
            p
        })
        .unwrap_or_default()
}

/// The project with the accessories of some devices written out as numbered part-line keys, for the part-line rules to
/// read. Only those devices are copied.
pub(crate) struct Keyed<'a> {
    pub(crate) doc: &'a Document,
    devices: BTreeMap<DeviceId, ecad_model::Device>,
}

impl Keyed<'_> {
    /// Device `c` as the rules read it.
    pub(crate) fn device(&self, c: DeviceId) -> Option<&ecad_model::Device> {
        self.devices.get(&c).or_else(|| self.doc.devices().get(&c))
    }
}

/// `doc` with the accessories of the devices in `cs` (all devices when `None`) as numbered part-line keys.
pub(crate) fn keyed<'a>(doc: &'a Document, cs: Option<&[DeviceId]>) -> Keyed<'a> {
    let of = |(c, d): (DeviceId, &ecad_model::Device)| {
        (!d.accessories.is_empty()).then(|| {
            let mut d = d.clone();
            d.properties.extend(as_keys(&d.accessories));
            d.accessories.clear();
            (c, d)
        })
    };
    let devices = match cs {
        Some(cs) => cs.iter().filter_map(|c| Some((*c, doc.devices().get(c)?))).filter_map(of).collect(),
        None => doc.devices().iter().map(|(c, d)| (*c, d)).filter_map(of).collect(),
    };
    Keyed { doc, devices }
}

/// `ops` (planned on `keyed`) read back onto the project: every op on a device (its numbered
/// part-line keys and any `ModifyDevice` planned on the keyed copy) is replayed on that device's keyed copy, and the
/// result is one `ModifyDevice` from the real device, its keys read back into typed accessories; other ops pass as
/// they are.
///
/// # Errors
/// A part line that does not read; more contacts together than a device has.
pub(crate) fn fold(keyed: &Keyed<'_>, ops: Vec<Op>) -> Result<Vec<Op>, CmdError> {
    let real = keyed.doc;
    let mut work: BTreeMap<DeviceId, ecad_model::Device> = BTreeMap::new();
    let mut out = Vec::new();
    let mut order: Vec<DeviceId> = Vec::new();
    for op in ops {
        let c = match &op {
            Op::SetProperty { object: ObjectRef::Device(c), key, .. } if key.starts_with(PART_PREFIX) => *c,
            Op::ModifyDevice { id, .. } if keyed.devices.contains_key(id) => *id,
            _ => {
                out.push(op);
                continue;
            }
        };
        let d = match work.entry(c) {
            std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::btree_map::Entry::Vacant(e) => {
                let Some(d) = keyed.device(c) else { continue };
                order.push(c);
                e.insert(d.clone())
            }
        };
        match op {
            Op::SetProperty { key, after, .. } => {
                match after {
                    Some(v) => d.properties.insert(key, v),
                    None => d.properties.remove(&key),
                };
            }
            Op::ModifyDevice { after, .. } => *d = after,
            _ => {}
        }
    }
    let mut first = Vec::new();
    for c in order {
        let (Some(d), Some(v)) = (real.devices().get(&c), work.remove(&c)) else { continue };
        let keys: Properties = v.properties.iter().filter(|(k, _)| k.starts_with(PART_PREFIX)).map(|(k, x)| (k.clone(), x.clone())).collect();
        let mut after = v;
        after.properties.retain(|k, _| !k.starts_with(PART_PREFIX));
        after.accessories = from_keys(&keys)?;
        crate::references::devices::parse::parts_fit(&after, &crate::devices::tags::tag_words(real, c))?;
        if after != *d {
            first.push(Op::ModifyDevice { id: c, before: d.clone(), after });
        }
    }
    first.extend(out);
    Ok(first)
}

/// `setprop part.<n>.<field>` on device `c`: the part-line rules on the keyed copy, read back into one
/// `ModifyDevice`.
///
/// # Errors
/// The part-line rules' refusals.
pub(crate) fn key_record(doc: &Document, c: DeviceId, key: &str, value: Option<&str>) -> Result<Option<Op>, CmdError> {
    let keyed = keyed(doc, Some(&[c]));
    let after = crate::reports::bom::setprop_rule(&keyed, c, key, value)?;
    let before = keyed.device(c).and_then(|d| d.properties.get(key)).cloned();
    if before == after {
        return Ok(None);
    }
    let op = Op::SetProperty { object: ObjectRef::Device(c), key: key.to_string(), before, after };
    Ok(fold(&keyed, vec![op])?.into_iter().next())
}
