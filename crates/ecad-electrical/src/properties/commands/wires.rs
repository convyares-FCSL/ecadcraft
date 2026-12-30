//! The rows of `setprop` for a wire's and a cable's
//! keys. The keys that became [`ecad_model::Wire`] fields build one `ModifyWire`; the wire number
//! and the potential belong to the whole net and keep their own commands; a wire's other keys are
//! its display choices and defaults-registry values, or refused. A cable is written whole: every
//! key but its tag and fixed flag (the tag rows' conflicts) builds one `ModifyCable`.

use ecad_model::naming::tag::TAG_KEY;
use ecad_model::naming::words::Word;
use ecad_model::{Document, ObjectRef, Op, Wire, WireId};

use crate::error::{CmdError, msg};
use crate::properties::commands::{Build, PropRule};
use ecad_model::registry::Level;

/// The `setprop` key of a wire's size.
pub(crate) const SIZE: &str = "size";
/// The `setprop` key of a wire's colours.
pub(crate) const COLOURS: &str = "colours";
/// The `setprop` key of a wire's run length, in metres.
pub(crate) const LENGTH: &str = "length";

/// The refusal of a key a wire does not have.
pub(crate) fn no_such_key(key: &str) -> CmdError {
    let shown = crate::cables::clip(key);
    CmdError::refused(format!(
        "A wire has no property {shown:?}: its values are size, colours, length and the rating inputs (`rating`); its number and potential belong to its net (`wirenumber`, `potential`)."
    ))
}

/// These rows, asked before [`crate::properties::commands::PROP_RULES`].
pub(crate) static RULES: &[PropRule] = &[
    PropRule { what: "wire number and potential", claims: |_, o, k| is_wire(o) && is_net_key(k), build: Build::Value(net_key) },
    PropRule {
        what: "wire size and colours",
        claims: |_, o, k| is_wire(o) && (k == SIZE || k == COLOURS || k == LENGTH),
        build: Build::Record(wire_value),
    },
    PropRule { what: "wire rating inputs", claims: |_, o, k| is_wire(o) && rating_key(k).is_some(), build: Build::Record(wire_rating) },
    PropRule { what: "wire type", claims: |_, o, k| is_wire(o) && k == ecad_model::connectivity::wiring::WIRE_TYPE, build: Build::Record(wire_type) },
    PropRule { what: "wire display choices and registry values", claims: |_, o, _| is_wire(o), build: Build::Value(wire_display) },
    PropRule {
        what: "cable values, cores and Spare",
        claims: |_, o, k| matches!(o, ObjectRef::Cable(_)) && k != TAG_KEY,
        build: Build::Record(cable_value),
    },
];

/// A cable's value by `setprop`: one `ModifyCable`. `cores` stores the cores it
/// offers, `unused.<label>` and `drain.<label>` a core's purpose, `group.<label>` the pair or group it is in, `colour.<label>` its own colour, `shield` and `cable_type` the typed fields; any other
/// key is refused.
///
/// # Errors
/// A cable that is not there; a bad offer; a shield that is not a word of [`ecad_model::objects::styles::cable::Shield`];
/// an `unused.` or `drain.` key naming no core.
pub(crate) fn cable_value(doc: &Document, o: ObjectRef, key: &str, value: Option<&str>) -> Result<Option<Op>, CmdError> {
    let ObjectRef::Cable(k) = o else { return Err(CmdError::NotFound(ecad_model::Noun::Object)) };
    let cab = doc.cables().get(&k).ok_or(CmdError::NotFound(ecad_model::Noun::Object))?;
    if let Some(core) = key.strip_prefix(crate::styles::cable::GROUP_PREFIX) {
        return crate::styles::cable::group_op(doc, k, core, value);
    }
    if let Some(core) = key.strip_prefix(crate::styles::cable::COLOUR_PREFIX) {
        return crate::styles::cable::colour_op(doc, k, core, value);
    }
    if crate::styles::cable::is_purpose_key(key) {
        return Ok(crate::styles::cable::purpose_ops(doc, k, key, value)?.into_iter().next());
    }
    // Its part's fields, its run length and its glands: cableedit's rules (a half of the part pairs with the other half it has).
    {
        use crate::cables::CableField as F;
        let field = F::ALL
            .into_iter()
            .filter(|f| {
                matches!(
                    f,
                    F::Manufacturer
                        | F::ManufacturerPartNo
                        | F::Supplier
                        | F::SupplierPartNo
                        | F::PackSize
                        | F::Supplied
                        | F::OnBom
                        | F::Length
                        | F::Gland(_)
                        | F::ShieldInside(_)
                        | F::ShieldEarthed(_)
                )
            })
            .find(|f| f.key() == key);
        if let Some(f) = field {
            let text = value.map(str::trim).filter(|v| !v.is_empty()).map(str::to_string);
            let mut set = crate::cables::commands::cables::CableInput::default();
            *set.slot(f) = Some(text);
            let mut ids = ecad_model::IdAllocator::seeded(0);
            let mut high = crate::devices::tags::TagHigh::default();
            let (ops, _, _) = crate::cables::commands::cables::edit_ops(doc, &mut ids, &mut high, k, &set, false)?;
            // One record is written here, so a gland's own values are made by their own command.
            if ops.iter().any(|o| matches!(o, Op::SetStyle { .. })) {
                return Err(CmdError::refused("Give a gland its own values with `customtype`."));
            }
            return Ok(ops.into_iter().find(|o| matches!(o, Op::ModifyCable { .. })));
        }
    }
    let value = value.map(str::trim).filter(|v| !v.is_empty());
    let mut after = cab.clone();
    if let Some(r) = cable_rating_key(key) {
        let checked = value.map(|v| crate::circuits::commands::check_value(doc, r, v)).transpose()?;
        crate::circuits::commands::set_cable(doc, &mut after, r, checked.as_deref());
        return Ok(Op::modify_cable(k, cab, after));
    }
    // The cable type is a field; its cores follow it. A type's name or ID; an ID
    // naming no type is kept, as wire types are (a check row).
    if key == crate::styles::cable::CABLE_TYPE {
        after.cable_type = match value {
            None => None,
            Some(v) => Some(crate::styles::cable::named(doc, v).ok().or_else(|| ecad_model::StyleRef::parse(v)).ok_or_else(|| {
                CmdError::not_found("cable type", format!("No cable type {:?} in this project's standards.", crate::cables::clip(v)))
            })?),
        };
        crate::styles::cable::sync_offered_cores(doc, cab, &mut after);
        return Ok(Op::modify_cable(k, cab, after));
    }
    if key == crate::cables::CableField::Shield.key() {
        after.shield = match value {
            None => None,
            Some(v) => Some(<ecad_model::objects::styles::cable::Shield as Word>::parse(v).ok_or_else(|| {
                CmdError::refused(format!("{:?} is not a shield: give none, overall, pairs or overall+pairs.", crate::cables::clip(v)))
            })?),
        };
        return Ok(Op::modify_cable(k, cab, after));
    }
    // A planned end's location or function is an entry of the project's list, set by its tag with `cableedit`.
    if [crate::cables::Side::From, crate::cables::Side::To]
        .into_iter()
        .any(|s| key == crate::cables::CableField::EndLocation(s).key() || key == crate::cables::CableField::EndFunction(s).key())
    {
        return Err(CmdError::refused(
            "A cable end's location and function are set by their tag with cableedit {\"from\": {\"location\": \"+CAB1\"}}.",
        ));
    }
    if key == crate::cables::cores::CORES_KEY {
        let (offer, by) = value.map(crate::cables::cores::parse_cable_cores).transpose()?.unzip();
        let by = by.flatten();
        if by.as_ref().is_some_and(|by| crate::cables::by_size::stands(doc, cab, by)) {
            return Ok(None);
        }
        after.offer = offer;
        crate::styles::cable::sync_offered_cores(doc, cab, &mut after);
        crate::styles::cable::keep_under_a_list(doc, cab, &mut after);
        // One record is written here, so a size is not taken off a core's wire.
        if by.is_some_and(|by| !by.give(doc, cab, &mut after).is_empty()) {
            return Err(CmdError::refused("A wire of this cable has a size of its own. Give the cores with `cableedit`, which clears it."));
        }
    } else if key == crate::cables::CableField::Description.key() {
        after.set_value(key, value).map_err(|e| CmdError::refused(e.to_string()))?;
    } else {
        return Err(crate::properties::commands::no_such_key(key));
    }
    Ok(Op::modify_cable(k, cab, after))
}

/// The `rating` key a `setprop` key on a cable names: `current_drawn`, or a rating input by its stored key
/// (`rating.basis`), `protected_by`; the cable type has its own row (its cores follow it).
fn cable_rating_key(key: &str) -> Option<&'static str> {
    crate::circuits::commands::KEYS.iter().find(|r| r.3 && r.1 == key && r.0 != "cable_type").map(|r| r.0)
}

fn is_wire(o: ObjectRef) -> bool {
    matches!(o, ObjectRef::Wire(_))
}

fn is_net_key(k: &str) -> bool {
    k == ecad_model::connectivity::wiring::WIRE_NUMBER_KEY
        || k == ecad_model::connectivity::WIRE_NUMBER_FIXED
        || k == ecad_model::connectivity::wiring::POTENTIAL_KEY
}

fn net_key(_: &Document, _: &ecad_model::registry::data::Registry, _: ObjectRef, key: &str, _: Option<&str>) -> Result<Option<String>, CmdError> {
    Err(CmdError::refused(if key == ecad_model::connectivity::wiring::POTENTIAL_KEY { msg::USE_POTENTIAL } else { msg::USE_WIRENUMBER }))
}

/// The `rating` key a `setprop` key on a wire names: `basis` or `rating.basis`, `current_drawn`,
/// `protected_by`.
fn rating_key(key: &str) -> Option<&'static str> {
    let k = key.strip_prefix("rating.").unwrap_or(key);
    crate::circuits::commands::KEYS.iter().find(|r| r.0 == k && r.2).map(|r| r.0)
}

fn wire_of(doc: &Document, o: ObjectRef) -> Result<(WireId, &Wire), CmdError> {
    match o {
        ObjectRef::Wire(c) => doc.wires().get(&c).map(|w| (c, w)).ok_or(CmdError::NotFound(ecad_model::Noun::Object)),
        _ => Err(CmdError::NotFound(ecad_model::Noun::Object)),
    }
}

/// The op setting `after` on wire `c`, `None` when nothing changes.
fn modify(c: WireId, before: &Wire, after: Wire) -> Option<Op> {
    (after != *before).then(|| Op::ModifyWire { id: c, before: before.clone(), after })
}

/// A wire's size, colours or run length, checked.
///
/// # Errors
/// A value that is not a size (`2.5`, `18 AWG`), a colour list (`BU`, `GN/YE`) or a length in metres (a
/// cable length's words and bounds).
pub(crate) fn wire_value(doc: &Document, o: ObjectRef, key: &str, value: Option<&str>) -> Result<Option<Op>, CmdError> {
    let (c, w) = wire_of(doc, o)?;
    let value = value.map(str::trim).filter(|v| !v.is_empty());
    let mut after = w.clone();
    if key == LENGTH {
        after.length = match value {
            None => None,
            Some(v) => {
                Some(crate::cables::length_of(v).map(|m| ecad_model::objects::loose_part::Qty((m * 1000.0).round() as u64)).ok_or_else(|| {
                    CmdError::refused(format!(
                        "{:?} is not a length: give metres from {} to {} (12.5, 12.5 m).",
                        crate::cables::clip(v),
                        crate::cables::MIN_LENGTH,
                        crate::cables::MAX_LENGTH
                    ))
                })?)
            }
        };
    } else if key == SIZE {
        after.size = match value {
            None => None,
            Some(v) => Some(crate::wires::by_hand::size(v)?),
        };
    } else {
        after.colours = match value {
            None => None,
            Some(v) => Some(crate::wires::by_hand::colours(v)?),
        };
    }
    Ok(modify(c, w, after))
}

/// A wire's own wire type: a style reference of catalogue `wire`, or nothing
/// to clear it. A reference to a type that does not exist is kept and shown as a check row.
///
/// # Errors
/// A value that is not a style reference (a built-in word or `#` and 32 hex digits).
pub(crate) fn wire_type(doc: &Document, o: ObjectRef, _: &str, value: Option<&str>) -> Result<Option<Op>, CmdError> {
    let (c, w) = wire_of(doc, o)?;
    let mut after = w.clone();
    after.wire_type = match value.map(str::trim).filter(|v| !v.is_empty()) {
        None => None,
        Some(v) => {
            Some(ecad_model::StyleRef::parse(v).ok_or_else(|| CmdError::refused(format!("{:?} is not a wire type's ID.", crate::cables::clip(v))))?)
        }
    };
    Ok(modify(c, w, after))
}

/// A wire's rating input, checked as `rating` checks it.
///
/// # Errors
/// The value's range, in words ([`crate::circuits::commands::check_value`]).
pub(crate) fn wire_rating(doc: &Document, o: ObjectRef, key: &str, value: Option<&str>) -> Result<Option<Op>, CmdError> {
    let (c, w) = wire_of(doc, o)?;
    let key = rating_key(key).ok_or_else(|| no_such_key(key))?;
    let checked = match value.map(str::trim).filter(|v| !v.is_empty()) {
        None => None,
        Some(v) => Some(crate::circuits::commands::check_value(doc, key, v)?),
    };
    let mut after = w.clone();
    crate::circuits::commands::set_wire(doc, &mut after, key, checked.as_deref());
    Ok(modify(c, w, after))
}

/// A wire's display choice or defaults-registry value: checked by its registry entry; any other
/// key is refused.
///
/// # Errors
/// [`no_such_key`]; a value the entry does not take.
pub(crate) fn wire_display(
    _: &Document, registry: &ecad_model::registry::data::Registry, _: ObjectRef, key: &str, value: Option<&str>,
) -> Result<Option<String>, CmdError> {
    let entry = registry.find(key).filter(|e| e.allows(Level::Object)).ok_or_else(|| no_such_key(key))?;
    match value.map(str::trim).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v) if entry.parse(v).is_some() => Ok(Some(v.to_string())),
        Some(v) => Err(CmdError::refused(format!("{:?} is not a value of {}.", crate::cables::clip(v), entry.label))),
    }
}
