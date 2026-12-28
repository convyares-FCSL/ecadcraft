//! PLC parts: the `plcpart` catalogue, what the project keeps of the library entry of each PLC part it uses. A record's
//! name is the part's Manufacturer Part No, and it holds the part's terminals ([`crate::plc::terminals`]), which are
//! written whole by `plcterminals`, not a field at a time.

use ecad_model::objects::styles::StyleBody;
use ecad_model::registry::data::Slot;
use ecad_model::registry::styles::{Catalogue, Field, Reach, Refused, no_implicit};
use ecad_model::registry::{Entry, Kind, Value};
use ecad_model::{DeviceId, DeviceType, Document, Op, StyleCatalogue, StyleRef, Subject};

/// Who makes the part.
const MANUFACTURER: &str = "manufacturer";

static FIELDS: [Field; 1] = [Field {
    key: MANUFACTURER,
    label: ecad_model::objects::fields::FieldId::TypeMaker.label(),
    kind: Kind::Parsed { max_chars: 64, parse: |_| true },
    slot: Slot::new(&crate::defaults::data::DATA),
    over: None,
}];

fn choices() -> Vec<&'static Entry> {
    Vec::new()
}

/// The PLC part catalogue.
pub static CATALOGUE: Catalogue = Catalogue {
    catalogue: StyleCatalogue::PlcPart,
    plural: "PLC parts",
    one: "PLC part",
    fields: &FIELDS,
    builtins: &[],
    choices,
    project_field: None,
    body,
    typed: None,
    adjust: None,
    set,
    implicit: no_implicit,
    reach,
};

/// The pages of the slots that have the part number the record had or has: their cells show its terminals.
fn reach(doc: &Document, op: &Op, _: &StyleRef) -> Reach {
    let Op::SetStyle { before, after, .. } = op else { return Reach::Every };
    let names: Vec<String> = [before, after].into_iter().flatten().map(|r| r.name_str().to_lowercase()).collect();
    let of_part = |d: &ecad_model::Device| {
        let no = d.main.as_deref().filter(|_| matches!(d.device_type, DeviceType::PlcSlot(_))).and_then(|p| p.manufacturer_part_no());
        no.is_some_and(|n| names.contains(&n.trim().to_lowercase()))
    };
    let slots = doc.devices().iter().filter(|(_, d)| of_part(d)).map(|(c, _)| *c);
    Reach::Also(slots.flat_map(|c| doc.representations_of(Subject::Device(c)).map(|(_, r)| r.page)).collect())
}

fn body<'a>(_: &'a Document, b: &'a StyleBody, key: &str) -> Option<Value<'a>> {
    let part = b.plc_part().filter(|_| key == MANUFACTURER)?;
    part.manufacturer.as_ref().map(|m| Value::Text(m.as_str()))
}

fn set(b: &mut StyleBody, key: &str, value: Option<&str>) -> Result<(), Refused> {
    match b {
        StyleBody::PlcPart(p) if key == MANUFACTURER => {
            p.manufacturer = value.map(ecad_model::naming::text::Text::new).transpose().map_err(|e| Refused(format!("{key}: {e}")))?;
            Ok(())
        }
        StyleBody::PlcPart(_) => Err(Refused(format!("PLC parts have no field {key:?}."))),
        other => Err(super::wrong_body(other, CATALOGUE.one)),
    }
}

/// The slots whose part is record `id`, whether or not they have terminals of their own.
pub(crate) fn slots_of(doc: &Document, id: &StyleRef) -> impl Iterator<Item = DeviceId> {
    doc.devices().iter().filter_map(move |(c, d)| {
        let main = d.main.as_deref().filter(|_| matches!(d.device_type, DeviceType::PlcSlot(_)))?;
        let (_, found, _) = doc.plc_part_record(main.manufacturer_part_no()?, main.manufacturer())?;
        (found == id).then_some(*c)
    })
}
