//! The rows of `setprop` for a device's keys that became
//! [`ecad_model::Device`] fields. Each builds one `ModifyDevice`.

use ecad_model::naming::text::TextError;
use ecad_model::objects::panel::Datasheet;
use ecad_model::{Device, DeviceId, DeviceShape, Document, ObjectRef, Op, TextField};

use crate::error::CmdError;
use crate::properties::commands::{Build, PropRule};

/// These rows, asked before [`crate::properties::commands::PROP_RULES`].
pub(crate) static RULES: &[PropRule] = &[
    PropRule {
        what: "terminal numbering",
        claims: |doc, o, k| match o {
            ObjectRef::Device(c) => {
                crate::terminal_strips::numbering::is_key(k)
                    && doc.devices().get(&c).is_some_and(|d| matches!(d.device_type, ecad_model::DeviceType::TerminalStrip(_)))
            }
            _ => false,
        },
        build: Build::Record(crate::terminal_strips::numbering::value),
    },
    PropRule {
        what: "polarity",
        claims: |_, o, k| matches!(o, ObjectRef::Device(_)) && k == crate::devices::polarity::HAS_POLARITY_KEY,
        build: Build::Record(crate::devices::polarity::value),
    },
    PropRule { what: "user fields", claims: |_, _, k| k.starts_with(crate::user_fields::PREFIX), build: Build::Record(crate::user_fields::setprop) },
    PropRule {
        what: "device text fields",
        claims: |_, o, k| matches!(o, ObjectRef::Device(_)) && TextField::of_key(k).is_some(),
        build: Build::Record(text_value),
    },
    PropRule {
        what: "connector fields",
        claims: |_, o, k| matches!(o, ObjectRef::Device(_)) && crate::connectors::is_field_key(k),
        build: Build::Record(connector_value),
    },
    PropRule {
        what: "datasheet values",
        claims: |_, o, k| matches!(o, ObjectRef::Device(_)) && DATASHEET_KEYS.contains(&k),
        build: Build::Record(datasheet_value),
    },
    PropRule {
        what: "the terminals along an edge of its front",
        claims: |_, o, k| matches!(o, ObjectRef::Device(_)) && crate::panel::terminals::edge_of(k).is_some(),
        build: Build::Points(|doc, c, k, v| match crate::panel::terminals::edge_of(k) {
            Some(edge) => crate::panel::terminals::typed(doc, c, edge, v),
            None => Err(CmdError::NotFound(ecad_model::Noun::Object)),
        }),
    },
    PropRule {
        what: "contacts",
        claims: |_, o, k| matches!(o, ObjectRef::Device(_)) && k == crate::references::devices::parse::CONTACTS_KEY,
        build: Build::Record(contacts_value),
    },
    PropRule { what: "timer", claims: crate::devices::timers::is_key, build: Build::Timer },
    PropRule {
        what: "contact table",
        claims: |_, o, k| matches!(o, ObjectRef::Device(_)) && k == crate::references::devices::parse::MIRROR_KEY,
        build: Build::Record(table_value),
    },
    PropRule {
        what: "contact table descriptions",
        claims: |_, o, k| matches!(o, ObjectRef::Device(_)) && k == crate::references::devices::parse::DESCRIPTIONS_KEY,
        build: Build::Record(descriptions_value),
    },
    PropRule {
        what: "contact table rows",
        claims: |_, o, k| matches!(o, ObjectRef::Device(_)) && k == crate::references::devices::parse::ROWS_KEY,
        build: Build::Record(rows_value),
    },
    PropRule {
        what: "a rating field",
        claims: |doc, o, k| match o {
            ObjectRef::Device(c) => rating_field(doc, c, k).is_some(),
            _ => false,
        },
        build: Build::Record(rating_field_value),
    },
    PropRule {
        what: "device rating",
        claims: |doc, o, k| match o {
            ObjectRef::Device(c) => {
                k == ecad_model::objects::devices::RATING_KEY
                    || (k.starts_with(ecad_model::objects::devices::RATING_OF_PREFIX)
                        && doc.devices().get(&c).is_some_and(|d| {
                            matches!(d.device_type, ecad_model::DeviceType::Protection(_) | ecad_model::DeviceType::TerminalStrip(_))
                        }))
            }
            _ => false,
        },
        build: Build::Record(rating_value),
    },
];

/// A device's rating (its typed fields, or its note), a fuse bank's fuse rating or a strip's fuse
/// position rating, read by its group's reader ([`crate::devices::ratings`]): one `ModifyDevice`.
///
/// # Errors
/// The reader's refusals: ambiguous text (what is missing), a value the group does not have.
pub(crate) fn rating_value(doc: &Document, o: ObjectRef, key: &str, value: Option<&str>) -> Result<Option<Op>, CmdError> {
    let (c, d) = device_of(doc, o)?;
    let who = crate::devices::tags::tag_words(doc, c);
    let after = match key.strip_prefix(ecad_model::objects::devices::RATING_OF_PREFIX) {
        Some(p) if matches!(d.device_type, ecad_model::DeviceType::TerminalStrip(_)) => {
            crate::devices::ratings::with_position_rating(d, &who, &crate::terminal_strips::terminal_blocks::fuse_positions(doc, c), p, value)
        }
        Some(n) => crate::devices::ratings::with_output_rating(d, &who, &crate::symbols::rules::outputs(doc, c), n, value),
        // Blank is as its part says.
        None if value.is_none_or(|v| v.trim().is_empty()) => {
            crate::devices::ratings::with_rating(d, &who, None).map(|after| crate::libraries::parts::rated_as_its_part(doc, after))
        }
        None => crate::devices::ratings::with_rating(d, &who, value),
    }?;
    Ok((after != *d).then(|| Op::ModifyDevice { id: c, before: d.clone(), after }))
}

/// The rating field `rating.<word>` names on device `c`: a field of its group.
fn rating_field(doc: &Document, c: DeviceId, key: &str) -> Option<&'static ecad_model::objects::devices::RatingField> {
    let word = key.strip_prefix(ecad_model::objects::devices::RATING_OF_PREFIX)?;
    doc.devices().get(&c)?.device_type.group().rating_field(word)
}

/// One rating field (`rating.voltage` = `400 V`; empty clears it), read through the field's type:
/// one `ModifyDevice`.
///
/// # Errors
/// Refused with the field's label: not a value of its type, out of the group's range, or a kind of
/// device in the group without the field.
pub(crate) fn rating_field_value(doc: &Document, o: ObjectRef, key: &str, value: Option<&str>) -> Result<Option<Op>, CmdError> {
    use ecad_model::objects::devices::fields::FieldError;
    let (c, d) = device_of(doc, o)?;
    let Some(f) = rating_field(doc, c, key) else { return Ok(None) };
    let mut device_type = d.device_type.clone();
    (f.set)(&mut device_type, value).map_err(|e| {
        CmdError::refused(match e {
            FieldError::Bad(reason) => format!("{} takes {reason}.", f.label),
            FieldError::NotHere => format!("{} has no {}.", crate::devices::tags::tag_words(doc, c), f.label.to_lowercase()),
        })
    })?;
    if d.device_type.problem().is_none()
        && let Some(p) = device_type.problem()
    {
        return Err(CmdError::refused(format!("{}: {p}.", f.label)));
    }
    let after = Device { device_type, ..d.clone() };
    Ok((after != *d).then(|| Op::ModifyDevice { id: c, before: d.clone(), after }))
}

/// The contacts a part offers: one `ModifyDevice` of its group's `contacts`.
///
/// # Errors
/// A device whose group has no contacts; an unreadable offer ([`crate::references::devices::parse::with_contacts`]).
pub(crate) fn contacts_value(doc: &Document, o: ObjectRef, _: &str, value: Option<&str>) -> Result<Option<Op>, CmdError> {
    let (c, d) = device_of(doc, o)?;
    let after = crate::references::devices::parse::with_contacts(d, &crate::devices::tags::tag_words(doc, c), value)?;
    Ok((after != *d).then(|| Op::ModifyDevice { id: c, before: d.clone(), after }))
}

/// Where a switching device's contact table goes: one `ModifyDevice` of its
/// `contact_table`.
///
/// # Errors
/// An unreadable placement; not a switching device ([`crate::references::devices::parse::with_table`]).
pub(crate) fn table_value(doc: &Document, o: ObjectRef, _: &str, value: Option<&str>) -> Result<Option<Op>, CmdError> {
    let (c, d) = device_of(doc, o)?;
    let table = crate::references::devices::parse::table_of_typed(value)?;
    let after = crate::references::devices::parse::with_table(d, &crate::devices::tags::tag_words(doc, c), table)?;
    Ok((after != *d).then(|| Op::ModifyDevice { id: c, before: d.clone(), after }))
}

/// Whether a switching device's contact table prints descriptions: one `ModifyDevice`.
///
/// # Errors
/// A word that is not `shown` or `hidden`; a device with no contact table.
pub(crate) fn descriptions_value(doc: &Document, o: ObjectRef, _: &str, value: Option<&str>) -> Result<Option<Op>, CmdError> {
    let (c, d) = device_of(doc, o)?;
    let after = crate::references::devices::parse::with_descriptions(d, &crate::devices::tags::tag_words(doc, c), value)?;
    Ok((after != *d).then(|| Op::ModifyDevice { id: c, before: d.clone(), after }))
}

/// Which contacts a switching device's contact table lists: one `ModifyDevice` of its `contact_table_rows`.
///
/// # Errors
/// [`crate::references::devices::parse::with_rows`]'s refusals.
pub(crate) fn rows_value(doc: &Document, o: ObjectRef, _: &str, value: Option<&str>) -> Result<Option<Op>, CmdError> {
    let (c, d) = device_of(doc, o)?;
    let after = crate::references::devices::parse::with_rows(d, &crate::devices::tags::tag_words(doc, c), value)?;
    Ok((after != *d).then(|| Op::ModifyDevice { id: c, before: d.clone(), after }))
}

/// A connector's pins, pin names or half parts: one `ModifyDevice`.
///
/// # Errors
/// [`crate::connectors::with_field`]'s refusals.
pub(crate) fn connector_value(doc: &Document, o: ObjectRef, key: &str, value: Option<&str>) -> Result<Option<Op>, CmdError> {
    let (c, d) = device_of(doc, o)?;
    let after = crate::connectors::with_field(d, &crate::devices::tags::tag_words(doc, c), key, value)?;
    Ok((after != *d).then(|| Op::ModifyDevice { id: c, before: d.clone(), after }))
}

fn device_of(doc: &Document, o: ObjectRef) -> Result<(DeviceId, &Device), CmdError> {
    match o {
        ObjectRef::Device(c) => doc.devices().get(&c).map(|d| (c, d)).ok_or(CmdError::NotFound(ecad_model::Noun::Object)),
        _ => Err(CmdError::NotFound(ecad_model::Noun::Object)),
    }
}

/// The refusal of a text field's value, in words.
pub(crate) fn text_refusal(f: TextField, e: TextError) -> CmdError {
    let max = f.max_chars();
    CmdError::refused(match e {
        TextError::TooLong { .. } => format!("`{}` can be at most {max} characters.", f.key()),
        TextError::Hidden { .. } | TextError::Lines => format!("`{}` is one line with no control or hidden characters.", f.key()),
        TextError::Empty => format!("`{}` is empty.", f.key()),
    })
}

/// The device `d` with text field `f` set to `value`, checked.
///
/// # Errors
/// [`text_refusal`]'s words.
pub(crate) fn with_text(d: &Device, f: TextField, value: Option<&str>) -> Result<Device, CmdError> {
    d.with_text(f, value).map_err(|e| text_refusal(f, e))
}

/// A device's description, part number, manufacturer or supplier part number: one `ModifyDevice`.
///
/// # Errors
/// [`text_refusal`].
pub(crate) fn text_value(doc: &Document, o: ObjectRef, key: &str, value: Option<&str>) -> Result<Option<Op>, CmdError> {
    let (c, d) = device_of(doc, o)?;
    let f = TextField::of_key(key).ok_or(CmdError::NotFound(ecad_model::Noun::Object))?;
    let after = with_text(d, f, value)?;
    Ok((after != *d).then(|| Op::ModifyDevice { id: c, before: d.clone(), after }))
}

/// The `setprop` keys of a device's datasheet values: its size, how it mounts, where its rail is, its door cut-out, (a
/// terminal strip's) pitch, and its power values.
pub(crate) const DATASHEET_KEYS: [&str; 24] = [
    "size",
    "shape",
    "nose",
    "shoulder",
    "blocks",
    "mounting",
    "rail_at",
    "cut_out",
    "behind",
    "pitch",
    "heat_loss",
    "current_drawn",
    "inrush",
    "boost",
    "derating",
    "climate",
    "climate_name",
    "airflow",
    "heater_power",
    "cooling_power",
    "cooling_inside",
    "cooling_ambient",
    "cooling_per_kelvin",
    "diversity_group",
];

/// The refusal of a size that does not read.
pub(crate) const SIZE_WORDS: &str = "Size is width x height in mm, with the depth when it is known: 45x90x75, or 45x90.";
/// The refusal of a shape's length that does not read.
const SHAPE_LENGTH_WORDS: &str = "A shape's length is one number in mm, e.g. 45.";
/// The refusal of blocks that do not read.
const BLOCKS_WORDS: &str = "A block is width x height, at x,y from the bottom-left corner of the device, and its depth: 45x45 at 0,22.5 depth 68. A ; stands between two, and there are at most 8.";
/// The refusal of a shape on a device with no size.
const SHAPE_NEEDS_SIZE: &str = "Give the device its size first: a shape lies within it.";
/// The refusal of a rail's place that does not read.
pub(crate) const RAIL_AT_WORDS: &str =
    "Rail above lower edge is one length in mm, e.g. 35: from the lower edge of the device's front up to the middle of the rail.";
/// The refusal of a rail's place on a device that is for no rail.
const RAIL_AT_NEEDS_RAIL: &str = "rail_at: only a device on a rail has one. Set mounting to rail first.";
/// The refusal of a plain box on a device whose symbol says another shape.
const SHAPE_OF_SYMBOL: &str = "The symbol of this device gives it a shape. For a plain box, choose Custom with one block as large as the device.";
/// The refusal of a cut-out that does not read.
pub(crate) const CUT_OUT_WORDS: &str = "A cut-out is a diameter (22.5) or width x height (92x92) in mm.";
/// The refusal of a depth behind that does not read.
pub(crate) const BEHIND_WORDS: &str = "Depth behind is one length in mm, e.g. 48: how far the device reaches behind the door or wall; 0 for nothing.";
/// The refusal of a pitch that does not read.
pub(crate) const PITCH_WORDS: &str = "Pitch is the width of one position in mm, e.g. 5.2.";
/// The refusal of a pitch on a device that is not a terminal strip.
pub(crate) const PITCH_STRIPS_ONLY: &str = "Only a terminal strip has a pitch.";
/// The refusal of a derating that does not read.
pub(crate) const DERATING_WORDS: &str = "A derating is the temperature it starts at and the share lost per kelvin, e.g. 40C 2.5%/K.";
/// The refusal of a cooler's or heater's figure on a device that has none such.
fn climate_refusal(key: &str) -> CmdError {
    use ecad_model::Word as _;
    use ecad_model::objects::power::{Climate, ClimateFigure, ClimateKind};
    let takes = |k: &ClimateKind| match ClimateFigure::parse(key) {
        Some(f) => Climate::new(*k).figures().contains(&f),
        None => *k == ClimateKind::Custom,
    };
    let kinds = ClimateKind::ALL.iter().filter(|k| takes(k)).map(|k| k.word()).collect::<Vec<_>>().join(" or ");
    CmdError::refused(format!("{key}: only a device whose climate is {kinds} has one. Set climate first."))
}

/// The shape `sheet` of device `c` has with its `key` set to `value`: `shape` one of [`ShapeKind`]'s words, `nose` and `shoulder` of a
/// stepped one, or the `blocks` of a custom one ([`ecad_model::ShapeBlock`]). A custom shape starts as the parts the device had.
///
/// # Errors
/// A device with no size, or whose size is its positions; a value that does not read or lies past the size; a length of another shape.
fn shape_value(doc: &Document, c: DeviceId, sheet: &Datasheet, key: &str, value: Option<&str>) -> Result<Option<DeviceShape>, CmdError> {
    use crate::panel::shape::{read_blocks, steps};
    use ecad_model::geometry::units::{Mm, number_text};
    use ecad_model::objects::panel::{FacePt, Size2, read_mm};
    use ecad_model::{ShapeBlock, ShapeKind, Word as _};
    if crate::terminal_strips::strip_of(doc, c).is_some() {
        return Err(CmdError::refused("A terminal strip is as wide as its positions, and has no shape."));
    }
    let size = sheet.size.or_else(|| doc.sheet_of(c)?.size).ok_or_else(|| CmdError::refused(SHAPE_NEEDS_SIZE))?;
    let as_blocks = |of: Option<&DeviceShape>| {
        let of = of.filter(|s| !matches!(s, DeviceShape::Round));
        let block = |s: crate::panel::shape::Step| ShapeBlock {
            at: FacePt::new(s.area.x0, s.area.y0),
            size: Size2::new(s.area.width(), s.area.height()),
            depth: s.depth.map(Mm),
        };
        steps(&size, of).into_iter().map(block).collect::<Vec<_>>()
    };
    let length = |most: Option<Mm>, what: &str| -> Result<Option<Mm>, CmdError> {
        let Some(v) = value else { return Ok(None) };
        let v = read_mm(v, 1).and_then(|v| v.first().copied()).ok_or_else(|| CmdError::refused(SHAPE_LENGTH_WORDS))?;
        match most.filter(|m| v > m.0) {
            Some(m) => Err(CmdError::refused(format!("{key}: at most {}, the {what} of the device.", number_text(m.0, "mm")))),
            None => Ok(Some(Mm(v))),
        }
    };
    // What its symbol says is where a length typed on the device starts from.
    let said = doc.sheet_of(c).and_then(|s| s.shape.clone());
    let now = sheet.shape.as_ref().or(said.as_ref());
    match (key, now) {
        _ if key != "shape" && value.is_none() && sheet.shape.is_none() && now.is_some() => Ok(None),
        ("shape", now) => {
            let unknown = |v| CmdError::refused(ecad_model::naming::words::unknown_word_message(v, "shape", ShapeKind::WORDS));
            let kind = value.map_or(Ok(ShapeKind::Box), |v| ShapeKind::named(v).ok_or_else(|| unknown(v)))?;
            Ok(match kind {
                // Blank is as its symbol says, so a box is not one of them.
                ShapeKind::Box if value.is_some() && sheet.shape.is_none() && now.is_some() => return Err(CmdError::refused(SHAPE_OF_SYMBOL)),
                _ if now.is_some_and(|s| s.kind() == kind) => sheet.shape.clone(),
                ShapeKind::Box => None,
                ShapeKind::Round => Some(DeviceShape::Round),
                ShapeKind::Stepped => Some(DeviceShape::Stepped { nose: None, shoulder: None }),
                ShapeKind::Custom => Some(DeviceShape::Custom { blocks: as_blocks(now) }),
            })
        }
        ("nose", Some(DeviceShape::Stepped { shoulder, .. })) => {
            Ok(Some(DeviceShape::Stepped { nose: length(Some(size.height), "height")?, shoulder: *shoulder }))
        }
        ("shoulder", Some(DeviceShape::Stepped { nose, .. })) => {
            Ok(Some(DeviceShape::Stepped { nose: *nose, shoulder: length(size.depth, "depth")? }))
        }
        ("blocks", Some(DeviceShape::Custom { .. })) => {
            let blocks = value.map_or_else(|| Some(as_blocks(None)), read_blocks);
            let blocks = blocks.filter(|b| (1..=DeviceShape::MAX_BLOCKS).contains(&b.len())).ok_or_else(|| CmdError::refused(BLOCKS_WORDS))?;
            // A hundredth of a millimetre is what a sum of typed lengths may be out by.
            let past = |v: f64, most: Mm| v > most.0 + 0.01;
            let out = |b: &&ShapeBlock| {
                past(b.at.x.0 + b.size.width.0, size.width)
                    || past(b.at.y.0 + b.size.height.0, size.height)
                    || b.depth.zip(size.depth).is_some_and(|(d, most)| past(d.0, most))
            };
            match blocks.iter().find(out) {
                Some(b) => Err(CmdError::refused(format!("{} reaches past the size of the device, {}.", b.typed(), size.words()))),
                None => Ok(Some(DeviceShape::Custom { blocks })),
            }
        }
        _ => {
            let kind = if key == "blocks" { ShapeKind::Custom } else { ShapeKind::Stepped };
            Err(CmdError::refused(format!("{key}: only a device whose shape is {} has one. Set shape first.", kind.word())))
        }
    }
}

/// A device's datasheet value (`size` `45x90x75`, its [`shape_value`]s, `mounting` `rail`, `rail_at` `35`, `cut_out` `22.5` or `92x92`, `behind` `48`, `pitch`
/// `5.2`, `heat_loss` `12` W, `current_drawn`, `inrush` and `boost` in A, `derating` `40C
/// 2.5%/K`, `climate` one of [`ClimateKind`]'s words, each of its figures under its own key
/// (`airflow` `100`), `diversity_group` a name; null clears it), read through the
/// model's one reader and stored typed: one `ModifyDevice`.
///
/// # Errors
/// A value that does not read, in words ([`SIZE_WORDS`], [`CUT_OUT_WORDS`], [`BEHIND_WORDS`], [`PITCH_WORDS`],
/// [`DERATING_WORDS`], the mounting and climate words); a cooler's figure on a device that has none such; a pitch on a device that is not a terminal
/// strip ([`PITCH_STRIPS_ONLY`]); a power value out of its range.
pub(crate) fn datasheet_value(doc: &Document, o: ObjectRef, key: &str, value: Option<&str>) -> Result<Option<Op>, CmdError> {
    use ecad_model::Word;
    use ecad_model::geometry::units::{Amps, Mm, Watts, number_text};
    use ecad_model::objects::panel::{CutOutShape, DeviceSize, Mounting, read_mm};
    use ecad_model::objects::power::{Climate, ClimateFigure, ClimateKind, Derating};
    let (c, d) = device_of(doc, o)?;
    let value = value.map(str::trim).filter(|v| !v.is_empty());
    let mut sheet = (*d.datasheet).clone();
    let number = |unit: &str| -> Result<Option<f64>, CmdError> {
        value
            .map(|v| {
                // A number is short: anything longer is refused without echoing it whole.
                let shown: String = v.chars().take(32).collect();
                let more = if v.chars().count() > 32 { "…" } else { "" };
                ecad_model::objects::power::read_quantity(v, unit)
                    .filter(|_| v.chars().count() <= 32)
                    .ok_or_else(|| CmdError::refused(format!("{key}: give a number of {unit}, not \"{shown}{more}\".")))
            })
            .transpose()
    };
    match key {
        "size" => {
            sheet.size = value.map(|v| DeviceSize::read(v).ok_or_else(|| CmdError::refused(SIZE_WORDS))).transpose()?;
            if let Some((rail, size)) = sheet.rail_at.zip(sheet.size).filter(|(r, s)| r.0 >= s.height.0) {
                let (rail, height) = (number_text(rail.0, "mm"), number_text(size.height.0, "mm"));
                return Err(CmdError::refused(format!("size: its rail is {rail} above its lower edge, so it is higher than that, not {height}.")));
            }
        }
        "shape" | "nose" | "shoulder" | "blocks" => sheet.shape = shape_value(doc, c, &sheet, key, value)?,
        "mounting" => {
            sheet.mounting = value
                .map(|v| {
                    Mounting::parse(&v.to_lowercase())
                        .ok_or_else(|| CmdError::refused(ecad_model::naming::words::unknown_word_message(v, "mounting", <Mounting as Word>::WORDS)))
                })
                .transpose()?;
        }
        "rail_at" => {
            let read = |v: &str| read_mm(v, 1)?.first().copied().filter(|v| *v > 0.0);
            sheet.rail_at = value.map(|v| read(v).ok_or_else(|| CmdError::refused(RAIL_AT_WORDS))).transpose()?.map(Mm);
            let effective = doc.sheet_of(c);
            if let Some(rail) = sheet.rail_at {
                let on_rail = || crate::panel::footprint_of(doc, c).is_some_and(|f| f.place.rail.is_some());
                if effective.as_ref().and_then(|s| s.mounting) != Some(Mounting::Rail) && !on_rail() {
                    return Err(CmdError::refused(RAIL_AT_NEEDS_RAIL));
                }
                if let Some(size) = effective.and_then(|s| s.size).filter(|s| rail.0 >= s.height.0) {
                    return Err(CmdError::refused(format!("rail_at: less than {}, the height of the device.", number_text(size.height.0, "mm"))));
                }
            }
        }
        "cut_out" => sheet.cut_out = value.map(|v| CutOutShape::read(v).ok_or_else(|| CmdError::refused(CUT_OUT_WORDS))).transpose()?,
        "behind" => {
            let zero = |v: &str| v.trim_end_matches("mm").trim().parse::<f64>().is_ok_and(|n| n == 0.0).then_some(0.0);
            let read = |v: &str| zero(v).or_else(|| read_mm(v, 1)?.first().copied()).ok_or_else(|| CmdError::refused(BEHIND_WORDS));
            sheet.behind = value.map(read).transpose()?.map(ecad_model::geometry::units::Mm);
        }
        "pitch" => {
            if value.is_some() && !matches!(d.device_type, ecad_model::DeviceType::TerminalStrip(_)) {
                return Err(CmdError::refused(PITCH_STRIPS_ONLY));
            }
            sheet.pitch = value
                .map(|v| read_mm(v, 1).map(|n| ecad_model::geometry::units::Mm(n[0])).ok_or_else(|| CmdError::refused(PITCH_WORDS)))
                .transpose()?;
        }
        "heat_loss" => sheet.power.heat_loss = number("W")?.map(Watts),
        "current_drawn" => sheet.power.current_drawn = number("A")?.map(Amps),
        "inrush" => sheet.power.inrush = number("A")?.map(Amps),
        "boost" => sheet.power.boost = number("A")?.map(Amps),
        "derating" => sheet.power.derating = value.map(|v| Derating::read(v).ok_or_else(|| CmdError::refused(DERATING_WORDS))).transpose()?,
        "climate" => {
            let kind = value
                .map(|v| {
                    ClimateKind::named(v)
                        .ok_or_else(|| CmdError::refused(ecad_model::naming::words::unknown_word_message(v, "climate", <ClimateKind as Word>::WORDS)))
                })
                .transpose()?;
            // What it was typed as before keeps the figures the new kind has too.
            sheet.power.climate = kind.map(|k| sheet.power.climate.as_ref().map_or_else(|| Climate::new(k), |c| c.turned_into(k)));
        }
        "climate_name" => {
            let Some(Climate::Custom { name, .. }) = &mut sheet.power.climate else { return Err(climate_refusal(key)) };
            *name = value.map(|v| ecad_model::naming::text::Text::new(v).map_err(|e| CmdError::refused(format!("{key}: {e}")))).transpose()?;
        }
        "airflow" | "heater_power" | "cooling_power" | "cooling_inside" | "cooling_ambient" | "cooling_per_kelvin" => {
            let figure = ClimateFigure::parse(key).ok_or(CmdError::NotFound(ecad_model::Noun::Object))?;
            let climate = sheet.power.climate.take().filter(|c| c.figures().contains(&figure)).ok_or_else(|| climate_refusal(key))?;
            sheet.power.climate = Some(climate.with(figure, number(figure.unit())?));
        }
        "diversity_group" => {
            // A group the project has is stored in its own spelling.
            let groups = &doc.settings().power;
            sheet.power.diversity_group = value
                .map(|v| {
                    let v = groups.group(v).map_or(v, |g| g.name.as_str());
                    ecad_model::objects::power::GroupName::new(v).map_err(|e| CmdError::refused(format!("diversity_group: {e}")))
                })
                .transpose()?;
        }
        _ => return Err(CmdError::NotFound(ecad_model::Noun::Object)),
    }
    if let Some(why) = sheet.power.problem() {
        return Err(CmdError::refused(format!("{key}: {why}.")));
    }
    let after = Device { datasheet: Box::new(sheet), ..d.clone() };
    Ok((after != *d).then(|| Op::ModifyDevice { id: c, before: d.clone(), after }))
}
