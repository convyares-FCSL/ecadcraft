//! A symbol as the words of its file, made of its definition: for one that was drawn in a project.
//!
//! # Semantics
//! - What is written is read back at once by the reader of a source folder ([`crate::read`]). A symbol that comes back as another one is
//!   refused, so nothing of it is lost in silence.
//! - Its origin is not written: whoever takes it from the library gives it one.

use std::sync::Arc;

use ecad_model::objects::smart::{Once, Role};
use ecad_model::{ConnectionPointDef, Definition, DeviceType, DrawnFor, PanelSide, PartRole, Primitive, Pt, SymbolDefaults, Word};
use serde::Serialize;
use toml::de::DeTable;
use toml::{Table, Value};

use crate::contents::{About, Symbol};
use crate::findings::Findings;
use crate::rules::{FORMAT, joins_word};
use crate::{source, text};

/// Why a symbol can't stand in a library's file, as the end of a sentence.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unwritable {
    #[error(transparent)]
    Value(#[from] toml::ser::Error),
    #[error("a number of it is too high")]
    Number,
    /// What was written is not a symbol, in the words of who read it.
    #[error("{0}")]
    NotRead(String),
    #[error("what it is called, or how it joins a device, can't be written in a library")]
    About,
    #[error("something of its drawing, its points or how it works can't be written in a library")]
    Drawn,
}

/// `x` as a value of a file.
fn value(x: &impl Serialize) -> Result<Value, Unwritable> {
    Ok(Value::try_from(x)?)
}

fn figures<const N: usize>(x: [f64; N]) -> Value {
    Value::Array(x.into_iter().map(Value::Float).collect())
}

fn at(p: Pt) -> Value {
    figures([p.x, p.y])
}

fn words<T: AsRef<str>>(list: &[T]) -> Value {
    Value::Array(list.iter().map(|w| Value::String(w.as_ref().to_string())).collect())
}

/// Puts `x` under `key`, unless it says nothing.
fn put<T: Serialize + PartialEq + Default>(t: &mut Table, key: &str, x: &T) -> Result<(), Unwritable> {
    if *x != T::default() {
        t.insert(key.into(), value(x)?);
    }
    Ok(())
}

fn more(t: &mut Table, more: Option<&Role>) -> Result<(), Unwritable> {
    if let Some(role) = more {
        t.insert("more".into(), value(role)?);
    }
    Ok(())
}

/// One entry of `drawing`.
fn drawn(g: &Primitive, role: Option<&Role>) -> Result<Value, Unwritable> {
    let mut t = Table::new();
    match g {
        Primitive::Line { a, b } => {
            t.insert("line".into(), figures([a.x, a.y, b.x, b.y]));
        }
        Primitive::Circle { center, radius } => {
            t.insert("circle".into(), figures([center.x, center.y, *radius]));
        }
        Primitive::Arc { center, radius, start, end } => {
            t.insert("arc".into(), figures([center.x, center.y, *radius, *start, *end]));
        }
        Primitive::Point { at: p } => {
            t.insert("point".into(), at(*p));
        }
        Primitive::Polyline { vertices, closed, bulges } => {
            t.insert(if *closed { "shape" } else { "path" }.into(), Value::Array(vertices.iter().map(|p| at(*p)).collect()));
            put(&mut t, "bulges", bulges)?;
        }
        Primitive::Text { at: p, height, rotation, value: text, halign, valign, width } => {
            t.insert("text".into(), Value::String(text.clone()));
            t.insert("at".into(), at(*p));
            t.insert("height".into(), Value::Float(*height));
            put(&mut t, "rotation", rotation)?;
            put(&mut t, "halign", halign)?;
            put(&mut t, "valign", valign)?;
            if let Some(w) = width {
                t.insert("width".into(), Value::Float(*w));
            }
        }
    }
    more(&mut t, role)?;
    Ok(Value::Table(t))
}

/// One entry of `terminals`.
fn terminal(p: &ConnectionPointDef, role: Option<&Role>) -> Result<Value, Unwritable> {
    let mut t = Table::new();
    t.insert("key".into(), Value::String(p.key.to_string()));
    t.insert("at".into(), at(p.at));
    let printed = p.label.as_ref().map(ToString::to_string).unwrap_or_default();
    if printed != p.key.to_string() {
        t.insert("label".into(), Value::String(printed));
    }
    put(&mut t, "accepts", &p.accepts)?;
    for (word, v) in [("polarity", p.polarity.as_ref().map(value)), ("role", p.role.as_ref().map(value))] {
        if let Some(v) = v {
            t.insert(word.into(), v?);
        }
    }
    more(&mut t, role)?;
    Ok(Value::Table(t))
}

/// What the file of the symbol says.
fn table(about: &About, d: &Definition) -> Result<Table, Unwritable> {
    let mut t = Table::new();
    let text = |x: &str| Value::String(x.to_string());
    let whole = |n: u64| i64::try_from(n).map(Value::Integer).map_err(|_| Unwritable::Number);
    t.insert("format".into(), Value::Integer(FORMAT));
    t.insert("key".into(), text(&about.key));
    t.insert("number".into(), whole(about.number.into())?);
    t.insert("version".into(), whole(about.version)?);
    t.insert("name".into(), text(&about.name));
    if !about.names.is_empty() {
        t.insert("names".into(), Value::Table(about.names.iter().map(|(l, n)| (l.word().to_string(), text(n))).collect()));
    }
    t.insert("group".into(), text(about.group.word()));
    t.insert("joins".into(), text(joins_word(about.joins)));
    for (word, said) in [("replaces", &about.replaces), ("size_of", &about.size_of)] {
        if let Some(said) = said {
            t.insert(word.into(), text(said));
        }
    }
    if !about.letter.is_empty() {
        t.insert("letter".into(), text(&about.letter));
    }
    let poles: Vec<String> = about.poles.iter().map(|(k, power)| format!("{}{}", k.word(), if *power { " power" } else { "" })).collect();
    for (word, list) in [("search", &about.search), ("was", &about.was), ("poles", &poles), ("needs_wire", &about.needs_wire)] {
        if !list.is_empty() {
            t.insert(word.into(), words(list));
        }
    }
    put(&mut t, "may_stay_unwired", &about.may_stay_unwired)?;
    put::<PartRole>(&mut t, "part", &d.part_role)?;
    put::<DeviceType>(&mut t, "device", &d.device_type)?;
    put::<DrawnFor>(&mut t, "drawn_for", &d.drawn_for)?;
    put(&mut t, "bridges", &d.bridges)?;
    put::<SymbolDefaults>(&mut t, "defaults", &d.defaults)?;
    put::<PanelSide>(&mut t, "panel", &d.panel)?;
    let (drawing, terminals) = match &d.smart {
        None => {
            let drawing = d.graphics.iter().map(|g| drawn(&g.shape, None)).collect::<Result<Vec<_>, _>>()?;
            (drawing, d.connection_points.iter().map(|p| terminal(p, None)).collect::<Result<Vec<_>, _>>()?)
        }
        Some(smart) => {
            if let Some(repeat) = &smart.repeat {
                t.insert("repeat".into(), value(repeat)?);
            }
            if let Some(c) = &smart.contacts {
                let mut of = Table::new();
                of.insert("at".into(), at(c.at));
                of.insert("spacing".into(), Value::Float(c.spacing));
                put(&mut of, "worked_by", &c.worked_by)?;
                t.insert("contacts".into(), Value::Table(of));
            }
            let drawing = smart.graphics.iter().map(|Once { piece, more }| drawn(&piece.shape, more.as_ref())).collect::<Result<Vec<_>, _>>()?;
            (drawing, smart.points.iter().map(|Once { piece, more }| terminal(piece, more.as_ref())).collect::<Result<Vec<_>, _>>()?)
        }
    };
    t.insert("drawing".into(), Value::Array(drawing));
    if !terminals.is_empty() {
        t.insert("terminals".into(), Value::Array(terminals));
    }
    if !d.texts.is_empty() {
        let one = |s: &ecad_model::TextSlot| {
            let mut t = Table::new();
            t.insert("text".into(), value(&s.text)?);
            t.insert("at".into(), at(s.at));
            put(&mut t, "h", &s.h)?;
            put(&mut t, "v", &s.v)?;
            put(&mut t, "rotation", &s.rotation)?;
            Ok::<_, Unwritable>(Value::Table(t))
        };
        t.insert("texts".into(), Value::Array(d.texts.iter().map(one).collect::<Result<_, _>>()?));
    }
    put(&mut t, "works", &d.behaviour.main)?;
    put(&mut t, "also_works", &d.behaviour.further)?;
    Ok(t)
}

impl Symbol {
    /// The symbol that a library says `about` of and that is drawn as `definition`.
    ///
    /// # Errors
    /// Something of it can't stand in a library's file.
    pub fn of(about: &About, definition: &Definition) -> Result<Symbol, Unwritable> {
        let file: Arc<str> = format!("{}.toml", about.key).into();
        let text = text::symbol(&table(about, definition)?);
        let parsed = DeTable::parse(&text).map_err(|e| Unwritable::NotRead(e.message().to_string()))?;
        let mut findings = Findings::default();
        let read = source::symbol(&file, &text, parsed.get_ref(), &mut findings).map(|p| p.is);
        let why =
            || findings.kept().first().map_or_else(|| "it does not read back".to_string(), |f| format!("{} {}", f.what, f.write).trim().to_string());
        let made = read.ok_or_else(|| Unwritable::NotRead(why()))?;
        let plain = Definition { origin: None, derived_from: None, ..definition.clone() };
        if made.about != *about {
            return Err(Unwritable::About);
        }
        if made.definition != plain {
            return Err(Unwritable::Drawn);
        }
        Ok(made)
    }
}
