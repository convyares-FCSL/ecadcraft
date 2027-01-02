//! What the columns of each table mean: a row as a part, a terminal of one, or a type of terminal.
//!
//! # Semantics
//! - The columns are the stored words of the fields. A value is read by the type `ecad-model` has for it, so no file can widen what is
//!   allowed.
//! - The ratings of a part are the rating fields of its device type. A field that holds more than one value (a supply's voltages, a coil's
//!   control) is written whole, as a drawing shows it.

use std::fmt::Display;

use ecad_model::geometry::units::{Amps, Mm, Volts, Watts};
use ecad_model::naming::web::WebAddress;
use ecad_model::naming::words::{Word, flag};
use ecad_model::objects::bom::PackSizes;
use ecad_model::objects::device_front::{DeviceEdge, Seat};
use ecad_model::objects::devices::fields::{FieldError, FieldType};
use ecad_model::objects::devices::{DeviceGroup, RatingField};
use ecad_model::objects::loose_part::{ItemUnit, Qty};
use ecad_model::objects::panel::{CutOutShape, Datasheet, DeviceSize, Mounting};
use ecad_model::objects::parts::{OnBom, PartType};
use ecad_model::objects::wire_range::WireRange;
use ecad_model::{DeviceType, Language};

use crate::contents::{Cells, GoesWith, Link, Other, Part, PartTerminal, TerminalType, Written};
use crate::rules::{KEY_WORDS, clip, is_key};
use crate::table::{Is, Record, Value, Wrong, measured};
use crate::units::{self, Quantity};

/// `read`, with the reason of the type as what is wrong.
fn typed<T, E: Display>(text: &str, read: Result<T, E>) -> Result<Option<T>, Wrong> {
    read.map(Some).map_err(|e| Wrong(format!("`{}`: {e}", clip(text)), String::new()))
}

/// `read`, or that `text` is not what `example` is.
pub(crate) fn one_of<T>(text: &str, read: Option<T>, example: &str) -> Result<Option<T>, Wrong> {
    if read.is_none() { Wrong::new(format!("`{}` can't be read", clip(text)), format!("Write {example}")) } else { Ok(read) }
}

pub(crate) fn key(text: &str) -> Result<String, Wrong> {
    if is_key(text) { Ok(text.to_string()) } else { Wrong::new(format!("`{}` is not a key", clip(text)), format!("Write another: {KEY_WORDS}")) }
}

fn keys(text: &str) -> Result<Vec<String>, Wrong> {
    text.split(',').map(|k| key(k.trim())).collect()
}

pub(crate) fn link(text: &str) -> Result<Option<Link>, Wrong> {
    one_of(text, Link::read(text), "the key of a symbol, or the word of a library, a colon and the key")
}

/// A value that is no figure. A column hands on what [`Record::column`] says of it, so another kind does not come here.
pub(crate) fn words(value: Value<'_>) -> &str {
    match value {
        Value::Words(t) | Value::Rating { text: t, .. } => t,
        Value::Figure { .. } => "",
    }
}

/// The figures of a part that are no ratings, with the unit each is kept in.
const FIGURES: &[(&str, &str)] = &[
    ("stock_length", "m"),
    ("width", "mm"),
    ("height", "mm"),
    ("depth", "mm"),
    ("behind", "mm"),
    ("rail_at", "mm"),
    ("pitch", "mm"),
    ("heat_loss", "W"),
    ("current_drawn", "A"),
    ("inrush", "A"),
    ("boost", "A"),
];

/// The stored word of a group's rating field, which is the head of its column.
fn stored_word(group: DeviceGroup, field: &RatingField) -> String {
    match (group, field.word) {
        (DeviceGroup::PowerSupply, "current") => "output_current".into(),
        (DeviceGroup::PowerSupply, "power") => "output_power".into(),
        (DeviceGroup::PowerSupply, "apparent_power") => "rated_power".into(),
        (DeviceGroup::Indicator | DeviceGroup::PlcSlot, "power") => "power".into(),
        (_, w @ ("current" | "voltage" | "power" | "frequency" | "speed")) => format!("rated_{w}"),
        (_, w) => w.into(),
    }
}

/// The fields a column `head` may be, one for each group that has it.
fn ratings(head: &str) -> impl Iterator<Item = (DeviceGroup, &'static RatingField)> {
    let of = |g: DeviceGroup| g.rating_fields().iter().map(move |f| (g, f));
    DeviceGroup::ALL.iter().copied().flat_map(of).filter(move |(g, f)| stored_word(*g, f) == head)
}

/// The columns of a part in the order the program writes them, the ratings apart: these come between the two.
const FIRST: &[&str] = &["manufacturer", "manufacturer_part_no", "description", "device_type", "symbol"];
const LAST: &[&str] = &[
    "contacts",
    "width",
    "height",
    "depth",
    "mounting",
    "rail_at",
    "cut_out",
    "behind",
    "pitch",
    "heat_loss",
    "current_drawn",
    "inrush",
    "boost",
    "supplier",
    "supplier_part_no",
    "unit",
    "pack_size",
    "stock_length",
    "on_bom",
    "part_type",
    "comes_with",
    "accessories",
    "wire_sizes",
    "datasheet",
    "link",
    "note",
];

/// Whether the column `word` says what a part is: a list shows it, and a search reads it.
pub(crate) fn is_first(word: &str) -> bool {
    FIRST.contains(&word.split('.').next().unwrap_or(word))
}

/// Where the column `word` of a part stands among the others.
pub(crate) fn part_column(word: &str) -> (usize, usize) {
    let at = |list: &[&str]| list.iter().position(|w| *w == word);
    if let Some(i) = at(FIRST) {
        return (0, i);
    }
    let rating = || DeviceGroup::ALL.iter().flat_map(|g| g.rating_fields().iter().map(move |f| (*g, f))).position(|(g, f)| stored_word(g, f) == word);
    at(LAST).map(|i| (2, i)).unwrap_or_else(|| (1, rating().unwrap_or(usize::MAX)))
}

/// The device type `text` names: a group (`motor`), or a group and what kind it is of (`protection.mcb`).
fn device_type(text: &str) -> Option<DeviceType> {
    let (group, kind) = text.split_once('.').map_or((text, None), |(g, k)| (g, Some(k)));
    let group = DeviceGroup::parse(group)?;
    let plain = DeviceType::of_group(group);
    let Some(kind) = kind else { return Some(plain) };
    // The field that says the kind, where it is not the group's own.
    let field = match group {
        DeviceGroup::PowerSupply | DeviceGroup::Protection => None,
        DeviceGroup::Switching => Some("operator"),
        DeviceGroup::Motor => Some("kind"),
        DeviceGroup::Sensor => Some("sensing"),
        DeviceGroup::Indicator => Some("signal"),
        DeviceGroup::Connector => Some("family"),
        DeviceGroup::Load | DeviceGroup::TerminalStrip | DeviceGroup::PlcNode | DeviceGroup::PlcSlot | DeviceGroup::Busbar | DeviceGroup::General => {
            return None;
        }
    };
    let table = |key: &str, v: toml::Value| toml::Value::Table([(key.to_string(), v)].into_iter().collect());
    let empty = || toml::Value::Table(toml::Table::new());
    let counted = |n: &str| table(n, toml::Value::Integer(1));
    // As the model writes it: with data of its own, with a count that must be there, or as a bare word.
    let ways = [table(kind, empty()), table(kind, counted("ways")), table(kind, counted("channels")), toml::Value::String(kind.into())];
    ways.into_iter().find_map(|v| {
        let v = match field {
            None => v,
            Some(field) => {
                let mut of = toml::Value::try_from(&plain).ok()?.get(group.word())?.as_table()?.clone();
                of.insert(field.to_string(), v);
                toml::Value::Table(of)
            }
        };
        table(group.word(), v).try_into().ok()
    })
}

impl Part {
    /// Takes in the rating `head`, which the part's device type reads.
    fn rate(&mut self, head: &str, value: Value<'_>) -> Result<(), Wrong> {
        let Value::Rating { text, head: unit, comma_is_decimal } = value else { return Ok(()) };
        let Some(ty) = &mut self.device_type else {
            return Wrong::new("the row has no device_type to say what it rates", "Fill in device_type");
        };
        let none = |ty: &DeviceType| Wrong(format!("a device of the group {} has none here", ty.group().word()), "Leave it blank".into());
        let field = ratings(head).find(|(g, _)| *g == ty.group()).map(|(_, f)| f).ok_or_else(|| none(ty))?;
        let own = units::known(field.ty.unit());
        let mut written = Written { text: text.to_string(), unit };
        let said = match (unit, own) {
            (Some(unit), Some(own)) if unit.of != own.of => {
                let what = format!("a device of the group {} has it in {}", ty.group().word(), own.written);
                return Wrong::new(what, format!("Give it a table of its own, with {head} ({})", own.written));
            }
            (Some(unit), Some(own)) => match measured(text, unit, comma_is_decimal) {
                Ok((x, u)) => {
                    written = Written { text: x.to_string(), unit: Some(u) };
                    // Six figures are more than a datasheet gives: 10 hp shows as 7.457 kW.
                    let x = if u == own { x } else { u.to(x, own).and_then(|x| format!("{x:.5e}").parse().ok()).unwrap_or(x) };
                    // Alternating or direct is part of a rated voltage.
                    let kind = u.written.strip_prefix("V ").unwrap_or_default();
                    format!("{x} {} {kind}", own.written).trim_end().to_string()
                }
                // Two figures in one, such as 50/60 or 2.5-4.
                Err(_) if matches!(field.ty, FieldType::Frequency | FieldType::CurrentRange) && unit == own => format!("{text} {}", own.written),
                Err(e) => return Err(e),
            },
            _ => text.to_string(),
        };
        let mut rated = ty.clone();
        match (field.set)(&mut rated, Some(&said)) {
            Ok(()) => {}
            Err(FieldError::NotHere) => return Err(none(ty)),
            Err(FieldError::Bad(what)) => return Wrong::new(format!("`{}` can't be read", clip(text)), format!("Write {what}")),
        }
        if let Some(why) = rated.problem().filter(|w| ty.problem().as_ref() != Some(w)) {
            return Wrong::new(why, "Correct it, or leave it blank");
        }
        *ty = rated;
        self.written.insert(head.to_string(), written);
        Ok(())
    }

    fn figure(&mut self, word: &str, x: f64) -> Result<(), Wrong> {
        let length = || {
            let read = Datasheet { size: Some(DeviceSize::new(x, x, None)), ..Datasheet::default() }.problem().is_none().then_some(Mm(x));
            one_of(&x.to_string(), read, "a length more than 0 and at most 100000 mm")
        };
        match word {
            "stock_length" => self.line.stock_length = one_of(&x.to_string(), Qty::parse(&x.to_string()), "metres, more than 0 and at most 9999")?,
            "width" => self.width = length()?,
            "height" => self.height = length()?,
            "depth" => self.depth = length()?,
            _ => {
                let mut sheet = self.datasheet.clone();
                match word {
                    "behind" => sheet.behind = Some(Mm(x)),
                    "rail_at" => sheet.rail_at = length()?,
                    "pitch" => sheet.pitch = length()?,
                    "heat_loss" => sheet.power.heat_loss = Some(Watts(x)),
                    "current_drawn" => sheet.power.current_drawn = Some(Amps(x)),
                    "inrush" => sheet.power.inrush = Some(Amps(x)),
                    "boost" => sheet.power.boost = Some(Amps(x)),
                    _ => {}
                }
                if let Some(why) = sheet.problem().or_else(|| sheet.power.problem()) {
                    return Wrong::new(why, "Correct it, or leave it blank");
                }
                self.datasheet = sheet;
            }
        }
        Ok(())
    }
}

impl Record for Part {
    const COLUMNS: &'static [&'static str] = &[
        "manufacturer",
        "manufacturer_part_no",
        "supplier",
        "supplier_part_no",
        "description",
        "datasheet",
        "link",
        "unit",
        "pack_size",
        "on_bom",
        "contacts",
        "wire_sizes",
        "mounting",
        "cut_out",
        "part_type",
        "comes_with",
        "accessories",
        "device_type",
        "symbol",
        "note",
    ];
    const TRANSLATED: Option<&'static str> = Some("description");

    fn column(word: &str) -> Option<Is> {
        if Self::COLUMNS.contains(&word) {
            return Some(Is::Words);
        }
        if let Some((_, own)) = FIGURES.iter().find(|(w, _)| *w == word) {
            return Some(Is::Figure(own));
        }
        ratings(word).next()?;
        let mut of: Vec<Quantity> = ratings(word).filter_map(|(_, f)| units::known(f.ty.unit())).map(|u| u.of).collect();
        of.sort_unstable();
        of.dedup();
        Some(Is::Rating(of))
    }

    fn set(&mut self, word: &str, value: Value<'_>) -> Result<(), Wrong> {
        if let Value::Figure { x, unit, own } = value {
            self.figure(word, unit.to(x, own).unwrap_or(x))?;
            self.written.insert(word.to_string(), Written { text: x.to_string(), unit: Some(unit) });
            return Ok(());
        }
        let t = words(value);
        match word {
            "manufacturer" => self.line.manufacturer = typed(t, t.parse())?,
            "manufacturer_part_no" => self.line.manufacturer_part_no = typed(t, t.parse())?,
            "supplier" => self.line.supplier = typed(t, t.parse())?,
            "supplier_part_no" => self.line.supplier_part_no = typed(t, t.parse())?,
            "description" => self.line.description = typed(t, t.parse())?,
            "datasheet" => self.line.datasheet = typed(t, WebAddress::new(t))?,
            "link" => self.line.link = typed(t, WebAddress::new(t))?,
            "unit" => self.line.unit = one_of(t, ItemUnit::parse(t), &ItemUnit::WORDS.join(" or "))?,
            "pack_size" => {
                self.line.pack_size = one_of(t, PackSizes::parse(t), "whole numbers with commas between them (1, 5, 10)")?.unwrap_or_default()
            }
            "on_bom" => self.line.on_bom = one_of(t, OnBom::parse(t), &OnBom::WORDS.join(", "))?,
            "contacts" => self.contacts = Some(t.to_string()),
            "wire_sizes" => self.line.wire_sizes = one_of(t, WireRange::parse(t), "the thinnest and the thickest (0.14-4, 26-12 AWG)")?,
            "mounting" => self.datasheet.mounting = one_of(t, Mounting::parse(t), &Mounting::WORDS.join(", "))?,
            "cut_out" => self.datasheet.cut_out = one_of(t, CutOutShape::read(t), "a diameter in mm (22.5), or a width and a height (92x92)")?,
            "part_type" => self.part_type = one_of(t, part_type(t), "contact_block, suppressor, mounting, cover or another kind of accessory")?,
            "comes_with" => self.comes_with = goes_with(t)?,
            "accessories" => self.accessories = goes_with(t)?,
            "device_type" => self.device_type = one_of(t, device_type(t), "a group, or a group and a kind of it (protection.mcb)")?,
            "symbol" => self.symbols = t.split(',').filter_map(|k| link(k.trim()).transpose()).collect::<Result<_, _>>()?,
            "note" => self.note = Some(t.to_string()),
            _ => return self.rate(word, value),
        }
        Ok(())
    }

    fn translate(&mut self, language: Language, text: &str) {
        self.descriptions.insert(language, text.to_string());
    }

    fn written(&mut self) -> Option<&mut Cells> {
        Some(&mut self.written)
    }

    fn named(&self) -> Result<(), Wrong> {
        if self.line.manufacturer_part_no.is_some() { Ok(()) } else { Wrong::new("there is no manufacturer_part_no", "Fill it in") }
    }
}

/// A kind of accessory that `text` is the word of, or `custom:` and a name. A project's own list is not known to a library.
fn part_type(text: &str) -> Option<PartType> {
    PartType::parse(text).filter(|t| !matches!(t, PartType::Listed(_)))
}

/// The numbers in `text`, each with how many: `EX-S2, 2 x EX-L1`.
fn goes_with(text: &str) -> Result<Vec<GoesWith>, Wrong> {
    let one = |t: &str| {
        let counted = t.split_once(" x ").and_then(|(n, number)| Some((n.trim().parse::<u16>().ok().filter(|n| *n > 0)?, number.trim())));
        let (count, number) = counted.unwrap_or((1, t));
        Ok(typed(number, number.parse())?.map(|number| GoesWith { count, number }))
    };
    text.split(',').map(str::trim).filter(|t| !t.is_empty()).filter_map(|t| one(t).transpose()).collect()
}

/// Where a terminal is on the front of its part: `top 1 3`, the third place of the first row at the top.
fn seat(text: &str) -> Option<Seat> {
    let mut words = text.split_whitespace();
    let (edge, row, place) = (DeviceEdge::parse(words.next()?)?, words.next()?.parse().ok()?, words.next()?.parse().ok()?);
    Seat::new(edge, row, place).filter(|_| words.next().is_none())
}

impl Record for PartTerminal {
    const COLUMNS: &'static [&'static str] = &["manufacturer", "manufacturer_part_no", "terminal", "point", "front", "channel", "note"];

    fn set(&mut self, word: &str, value: Value<'_>) -> Result<(), Wrong> {
        let t = words(value);
        match word {
            "manufacturer" => self.manufacturer = typed(t, t.parse())?,
            "manufacturer_part_no" => self.manufacturer_part_no = typed(t, t.parse())?,
            "terminal" => self.terminal = t.to_string(),
            "point" => self.point = Some(t.to_string()),
            "front" => self.seat = one_of(t, seat(t), "an edge, the row inwards from it and the place along it (top 1 3)")?,
            "channel" => self.channel = Some(t.to_string()),
            _ => self.note = Some(t.to_string()),
        }
        Ok(())
    }

    fn written(&mut self) -> Option<&mut Cells> {
        Some(&mut self.written)
    }

    fn named(&self) -> Result<(), Wrong> {
        match (&self.manufacturer_part_no, self.terminal.is_empty()) {
            (None, _) => Wrong::new("there is no manufacturer_part_no", "Fill it in"),
            (_, true) => Wrong::new("there is no terminal", "Write what is printed at it"),
            _ => Ok(()),
        }
    }
}

impl Record for TerminalType {
    const COLUMNS: &'static [&'static str] = &[
        "key",
        "name",
        "short_name",
        "code",
        "symbol",
        "levels",
        "decks",
        "bridged",
        "breaks",
        "pe_level",
        "order",
        "rated_current",
        "rated_voltage",
        "wire_sizes",
        "replaces",
        "was",
    ];
    const TRANSLATED: Option<&'static str> = Some("name");

    fn column(word: &str) -> Option<Is> {
        match word {
            "rated_current" => Some(Is::Figure("A")),
            "rated_voltage" => Some(Is::Figure("V")),
            _ => Self::COLUMNS.contains(&word).then_some(Is::Words),
        }
    }

    fn set(&mut self, word: &str, value: Value<'_>) -> Result<(), Wrong> {
        if let Value::Figure { x, unit, own } = value {
            let is = unit.to(x, own).filter(|x| *x > 0.0);
            let is = one_of(&x.to_string(), is, "a figure above 0")?;
            match word {
                "rated_current" => self.rated_current = is.map(Amps),
                _ => self.rated_voltage = is.map(Volts),
            }
            self.written.insert(word.to_string(), Written { text: x.to_string(), unit: Some(unit) });
            return Ok(());
        }
        let t = words(value);
        let level = |n: &str| n.trim().parse::<u8>().ok().filter(|n| *n > 0);
        match word {
            "key" => self.key = key(t)?,
            "name" => self.name = t.to_string(),
            "short_name" => self.short_name = t.to_string(),
            "code" => {
                let sound = t.chars().all(|c| c.is_ascii_alphanumeric()) && t.starts_with(|c: char| c.is_ascii_alphabetic());
                let read = (sound && t.len() <= 8).then_some(t);
                self.code = one_of(t, read, "up to 8 letters and digits, a letter first")?.unwrap_or_default().to_string();
            }
            "symbol" => self.symbol = link(t)?,
            "decks" => self.decks = one_of(t, level(t), "a whole number, from 1 to 255")?,
            "order" => self.order = one_of(t, t.parse().ok(), "a whole number")?,
            "levels" => self.levels = t.split(',').map(|l| l.trim().to_string()).collect(),
            "bridged" => {
                let read: Option<Vec<Vec<u8>>> = t.split('/').map(|g| g.split(',').map(level).collect()).collect();
                self.bridged = one_of(t, read, "the numbers of the levels joined (1,2), with / between two bridges")?.unwrap_or_default();
            }
            "breaks" => self.breaks = one_of(t, flag(t), "yes or no")?.unwrap_or_default(),
            "pe_level" => self.pe_level = one_of(t, level(t), "the number of the level that is PE")?,
            "wire_sizes" => self.wire_sizes = one_of(t, WireRange::parse(t), "the thinnest and the thickest (0.14-4, 26-12 AWG)")?,
            "replaces" => self.replaces = Some(key(t)?),
            _ => self.was = keys(t)?,
        }
        Ok(())
    }

    fn translate(&mut self, language: Language, text: &str) {
        self.names.insert(language, text.to_string());
    }

    fn written(&mut self) -> Option<&mut Cells> {
        Some(&mut self.written)
    }

    fn named(&self) -> Result<(), Wrong> {
        if self.key.is_empty() { Wrong::new("there is no key", "Fill it in") } else { Ok(()) }
    }
}

impl Record for Other {
    const COLUMNS: &'static [&'static str] = &["key"];
    const OPEN: bool = true;

    fn set(&mut self, word: &str, value: Value<'_>) -> Result<(), Wrong> {
        if word == "key" {
            self.key = Some(key(words(value))?);
        }
        Ok(())
    }

    fn written(&mut self) -> Option<&mut Cells> {
        None
    }

    fn named(&self) -> Result<(), Wrong> {
        Ok(())
    }
}
