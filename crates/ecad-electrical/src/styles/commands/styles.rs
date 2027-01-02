//! The style commands' rules: the project's standard (`standard`), a
//! style's fields, name and copies (`setstyle`), deleting a style and moving its users
//! (`deletestyle`), and moving a style or a value to the standard (`promote`). Each function reads
//! the document and returns the ops to commit and what to report; reading another project's file
//! for a copy is the engine crate's.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Number;
use std::collections::BTreeMap;

use ecad_model::objects::styles::{MAX_STYLES_PER_CATALOGUE, StyleName, is_name};
use ecad_model::{Document, IdAllocator, LayerCopy, Library, LibraryId, ObjectRef, Op, StyleCatalogue, StyleLayer, StyleRef, Word};

use crate::commands::input::{Said, Words};

use crate::commands::request::{Reply, Request};
use crate::commands::run::{Access, Cx, Generic, Got, Io, Outcome, Pages, Read};
use crate::error::CmdError;
use crate::styles::commands::text::{RegistryValue, registry_value};
use crate::styles::{self};
use ecad_model::registry::data::Registry;
use ecad_model::registry::styles::{Catalogue, Layer};
use ecad_model::registry::{Entry, Kind};

/// Refusals, in words.
pub const STANDARD_FIRST: &str = "This project has no standard of its own. Make a standard first (`standard {new}`).";
pub use crate::styles::STYLE_NEEDS_NAME;
pub const NEEDS_NAME: &str = "A standard needs a name (1 to 64 characters, no control characters).";
pub const BUILTIN_KEPT: &str = "Built-in styles cannot be deleted; reset its fields instead.";
pub const NOTHING_TO_COPY: &str = "That project has no standard of its own; nothing to copy.";

/// The name of the standard picked from the libraries, which a standard of the project's own stands on; blank in a document without any.
pub fn picked_name(doc: &Document) -> String {
    doc.picked_standard().map(|(_, l)| l.name.to_string()).unwrap_or_default()
}
/// Most fields one `setstyle` call sets (a guard on hostile input: the record's own bound).
pub(crate) const MAX_FIELDS_PER_CALL: usize = ecad_model::objects::styles::MAX_FIELDS_PER_STYLE;

// ---------------------------------------------------------------------------------------------
// Parameters

/// `No catalogue "x"; the catalogues are text, location, …`
fn no_catalogue(registry: &Registry, w: &str) -> CmdError {
    CmdError::not_found("catalogue", format!("No catalogue {w:?}; the catalogues are {}.", styles::words(registry)))
}

/// The registry's catalogue `c`.
///
/// # Errors
/// A catalogue this registry does not have.
pub fn catalogue(registry: &Registry, c: StyleCatalogue) -> Result<&'static Catalogue, CmdError> {
    registry.catalogue(c).ok_or_else(|| no_catalogue(registry, c.word()))
}

/// The catalogue a call that may name none names (`promote {key}` names none).
///
/// # Errors
/// None named, or one the registry does not have.
pub(crate) fn required_catalogue(registry: &Registry, c: Option<StyleCatalogue>) -> Result<&'static Catalogue, CmdError> {
    let c = c.ok_or_else(|| CmdError::input(format!("`catalogue` is required: {}.", styles::words(registry))))?;
    catalogue(registry, c)
}

/// A style layer as a call names it: project or standard.
impl Words for StyleLayer {
    const WORDS: &'static [&'static str] = &["project", "standard"];

    fn read(text: &str) -> Option<StyleLayer> {
        match text.trim().to_ascii_lowercase().as_str() {
            "project" => Some(StyleLayer::Project),
            "standard" => Some(StyleLayer::Standard),
            _ => None,
        }
    }
}

/// The style a call names: `id`, else `name` (each trimmed).
///
/// # Errors
/// Neither given, or no style of the catalogue has it (or two share the name).
pub fn target(doc: &Document, cat: &Catalogue, id: Option<&str>, name: Option<&str>) -> Result<StyleRef, CmdError> {
    let t = id.or(name).map(str::trim).ok_or(CmdError::input("Name the style: `id` or `name`."))?;
    styles::find(doc, cat, t)
}

/// The layer a call writes: the project (the default) or its standard.
///
/// # Errors
/// The standard layer of a project without one.
pub fn layer(doc: &Document, layer: Option<StyleLayer>) -> Result<StyleLayer, CmdError> {
    match layer {
        None | Some(StyleLayer::Project) => Ok(StyleLayer::Project),
        Some(StyleLayer::Standard) if doc.company().is_some() => Ok(StyleLayer::Standard),
        Some(StyleLayer::Standard) => Err(CmdError::refused(STANDARD_FIRST)),
    }
}

/// What field `f` takes, in the registry's words.
pub(crate) fn field_rule(f: &ecad_model::registry::styles::Field) -> String {
    match f.kind {
        Kind::Length { min, max } if f.key == "height" => format!("{} is {min} to {max} mm (cap height)", f.key),
        Kind::Length { min, max } => format!("{} is {min} to {max} mm", f.key),
        Kind::Number { min, max } => format!("{} is a number from {min} to {max}", f.key),
        Kind::Choice(words) => format!("{} is one of {}", f.key, words.join(", ")),
        Kind::Flag => format!("{} is yes or no", f.key),
        Kind::Parsed { .. } if matches!(f.key, "colour" | "line_colour" | "fill") => {
            format!("{} is none, one IEC 60757 colour code (RD, BU…) or #rrggbb", f.key)
        }
        Kind::Parsed { .. } if std::ptr::eq(f, &crate::styles::heattransfer::FIELDS[0]) => {
            let r = ecad_model::objects::styles::heat::COEFFICIENTS;
            format!("{} is W/m²K from {} to {}", f.key, r.start(), r.end())
        }
        Kind::Parsed { .. }
            if f.key == styles::cable::TYPE_OUTER_DIAMETER || f.key == styles::gland::DIAMETER_FROM || f.key == styles::gland::DIAMETER_TO =>
        {
            format!("{} is 1 to 200 mm", f.key)
        }
        Kind::Parsed { .. } if f.key == styles::cable::TYPE_RATED_VOLTAGE => {
            format!("{} is a voltage, to earth and between cores (300/500 V, 0.6/1 kV) or one (600 V)", f.key)
        }
        Kind::Parsed { .. } if styles::is_web(f.key) => format!("{} is a web address, which starts with http:// or https://", f.key),
        Kind::Text { max_chars } | Kind::Parsed { max_chars, .. } => format!("{} is 1 to {max_chars} characters", f.key),
        Kind::Style(c) => format!("{} is a style of the {} catalogue (its ID or name)", f.key, c.catalogue),
    }
}

/// One entry of a call's `fields`, as given.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldInput {
    /// `null`: back to the inherited value.
    Clear,
    /// Text, or a number written as text.
    Value(String),
}

/// The field `key` of `cat`.
fn field_of(cat: &Catalogue, key: &str) -> Result<&'static ecad_model::registry::styles::Field, CmdError> {
    cat.field(key).ok_or_else(|| {
        let keys: Vec<&str> = cat.fields.iter().map(|f| f.key).collect();
        CmdError::not_found("field", format!("No field {key:?}; {} have {}.", cat.plural, keys.join(", ")))
    })
}

/// The stored text of `v` for field `f`, checked (`None`: clear it).
fn field_value(doc: &Document, f: &ecad_model::registry::styles::Field, v: FieldInput) -> Result<Option<String>, CmdError> {
    let typed = match v {
        FieldInput::Clear => return Ok(None),
        FieldInput::Value(s) => s.trim().to_string(),
    };
    if let Kind::Style(c) = f.kind {
        return styles::find(doc, c, &typed).map(|id| Some(id.text())).map_err(|_| CmdError::refused(format!("{}.", field_rule(f))));
    }
    // What is wrong with cores is said in their own words.
    if f.key == crate::styles::cable::TYPE_CORES {
        crate::cables::cores::parse_core_offer(&typed)?;
    }
    let parsed = match f.kind {
        Kind::Flag => ecad_model::registry::parse_input(f.kind, &typed),
        _ => ecad_model::registry::parse_value_in(doc, f.kind, &typed),
    }
    .ok_or_else(|| CmdError::refused(format!("{}.", field_rule(f))))?;
    Ok(Some(match parsed {
        ecad_model::registry::Value::Length(x) | ecad_model::registry::Value::Number(x) => format!("{x}"),
        ecad_model::registry::Value::Choice(w) => w.to_string(),
        ecad_model::registry::Value::Flag(b) => ecad_model::naming::words::flag_word(b).to_string(),
        ecad_model::registry::Value::Text(t) => t.to_string(),
        ecad_model::registry::Value::OwnStyle(id) => ecad_model::StyleRef::Own(id).text(),
        ecad_model::registry::Value::Size(s) => s.to_string(),
        ecad_model::registry::Value::Colours(c) => c.to_string(),
        ecad_model::registry::Value::Colour(c) => c.to_string(),
        ecad_model::registry::Value::Sheet(s) => s.text(),
        ecad_model::registry::Value::Margins(m) => ecad_model::document::sheet::margins_text(&m),
        ecad_model::registry::Value::CoreColours(c) => c.to_string(),
        ecad_model::registry::Value::CoreOffer(c) => c.to_string(),
        ecad_model::registry::Value::CableVoltage(v) => v.to_string(),
        ecad_model::registry::Value::Packs(p) => p.to_string(),
    }))
}

/// The `fields` of a call, each checked against the catalogue, in the order given.
///
/// # Errors
/// More than [`MAX_FIELDS_PER_CALL`], a field the catalogue does not have, or a value the field
/// does not take.
pub fn fields(doc: &Document, cat: &Catalogue, given: Vec<(String, FieldInput)>) -> Result<Vec<(String, Option<String>)>, CmdError> {
    if given.len() > MAX_FIELDS_PER_CALL {
        return Err(CmdError::refused(format!("At most {MAX_FIELDS_PER_CALL} fields per call.")));
    }
    let mut out = Vec::new();
    for (k, v) in given {
        let f = field_of(cat, &k)?;
        out.push((f.key.to_string(), field_value(doc, f, v)?));
    }
    Ok(out)
}

// ---------------------------------------------------------------------------------------------
// Users and their rewrites

/// `4 devices`, `1 wire`, `2 pages and 1 location box`: explicit users in words, with `boxes`
/// location boxes of their own style ([`styles::box_users`]).
pub fn users_words(users: &[(&'static str, ObjectRef)], boxes: usize) -> String {
    let (mut d, mut w, mut p) = (0, 0, 0);
    for (_, o) in users {
        match o {
            ObjectRef::Device(_) => d += 1,
            ObjectRef::Wire(_) | ObjectRef::Cable(_) => w += 1,
            ObjectRef::Page(_) => p += 1,
            ObjectRef::Project | ObjectRef::Standard => {}
        }
    }
    let one = |n: usize, s: &str, pl: &str| (n > 0).then(|| format!("{n} {}", if n == 1 { s } else { pl }));
    let parts: Vec<String> =
        [one(d, "device", "devices"), one(w, "wire", "wires"), one(p, "page", "pages"), one(boxes, "location box", "location boxes")]
            .into_iter()
            .flatten()
            .collect();
    parts.join(" and ")
}

fn props_of(doc: &Document, o: ObjectRef) -> Option<&ecad_model::Properties> {
    match o {
        ObjectRef::Device(c) => doc.devices().get(&c).map(|x| &x.properties),
        ObjectRef::Wire(c) => doc.wires().get(&c).map(|x| &x.display),
        ObjectRef::Cable(c) => doc.cables().get(&c).map(|x| &x.properties),
        ObjectRef::Page(p) => doc.pages().get(&p).map(|x| &x.display),
        ObjectRef::Project => Some(doc.display()),
        ObjectRef::Standard => doc.company().map(|s| &s.values),
    }
}

/// Ops moving every choice of `id` (objects', the project's and the standard's) to `to`.
pub(crate) fn rewrite_users(doc: &Document, cat: &Catalogue, id: &StyleRef, to: &StyleRef) -> Vec<Op> {
    let mut out = Vec::new();
    let mut put = |o: ObjectRef, key: &str| {
        // A wire's own type is its field.
        if let ObjectRef::Wire(w) = o
            && key == ecad_model::connectivity::wiring::WIRE_TYPE
        {
            if let Some(before) = doc.wires().get(&w).filter(|x| x.wire_type.as_ref() == Some(id)) {
                let mut after = before.clone();
                after.wire_type = Some(to.clone());
                out.push(Op::ModifyWire { id: w, before: before.clone(), after });
            }
            return;
        }
        // A cable's type is its field.
        if let ObjectRef::Cable(k) = o
            && key == styles::cable::CABLE_TYPE
        {
            if let Some(before) = doc.cables().get(&k).filter(|x| x.cable_type.as_ref() == Some(id)) {
                let mut after = before.clone();
                after.cable_type = Some(to.clone());
                styles::cable::sync_offered_cores(doc, before, &mut after);
                out.extend(Op::modify_cable(k, before, after));
            }
            return;
        }
        // A gland picked on a cable's ends is their field.
        if let ObjectRef::Cable(k) = o
            && key == styles::gland::PICKED
        {
            use ecad_model::document::doc::cable::EndGland;
            if let Some(before) = doc.cables().get(&k) {
                let mut after = before.clone();
                for e in [&mut after.ends.from, &mut after.ends.to].into_iter().filter(|e| e.gland.picked() == Some(id)) {
                    e.gland = EndGland::Type(to.clone());
                }
                out.extend(Op::modify_cable(k, before, after));
            }
            return;
        }
        let before = props_of(doc, o).and_then(|p| p.get(key)).cloned();
        if before.as_deref().and_then(StyleRef::parse).as_ref() == Some(id) {
            match o {
                ObjectRef::Cable(k) => Op::set_cable_property(doc, &mut out, k, key, Some(to.text())),
                _ => out.push(Op::SetProperty { object: o, key: key.to_string(), before, after: Some(to.text()) }),
            }
        }
    };
    for (key, o) in styles::explicit_users(doc, cat, id) {
        put(o, key);
    }
    for e in (cat.choices)() {
        put(ObjectRef::Project, e.key);
        if doc.company().is_some() {
            put(ObjectRef::Standard, e.key);
        }
    }
    // An accessory's part type is its field.
    if cat.catalogue == ecad_model::StyleCatalogue::PartType {
        out.extend(styles::parttype::move_users(doc, id, to));
    }
    // A page type's frame and title block are its fields, and so is a page's own title block.
    if cat.catalogue == ecad_model::StyleCatalogue::Frame {
        out.extend(styles::page::move_frame(doc, id, to));
    }
    // A location box's own style is its field.
    for a in styles::box_users(doc, cat.catalogue, id) {
        out.extend(crate::continuations::commands::box_op(doc, a, |b| b.style = Some(to.clone())));
    }
    out
}

/// Whether the project's or the standard's own choice names `id`.
fn chosen_by_levels(doc: &Document, cat: &Catalogue, id: &StyleRef) -> bool {
    (cat.choices)().iter().any(|e| {
        [Some(doc.display()), doc.company().map(|s| &s.values)]
            .into_iter()
            .flatten()
            .any(|p| p.get(e.key).and_then(|v| StyleRef::parse(v)).as_ref() == Some(id))
    })
}

/// "-W01 and -W02 use X; give replace_with.": the cables using cable type `name` (the first
/// [`NAMED_CABLES`] by tag, then how many more), for a refusal.
fn cables_using(doc: &Document, users: &[(&'static str, ObjectRef)], name: &str) -> String {
    let mut tags: Vec<String> = users
        .iter()
        .filter_map(|(_, o)| match o {
            ObjectRef::Cable(k) => Some(crate::cables::cable_title(doc, *k)),
            _ => None,
        })
        .collect();
    tags.sort();
    let more = tags.len().saturating_sub(NAMED_CABLES);
    let verb = if tags.len() == 1 { "uses" } else { "use" };
    tags.truncate(NAMED_CABLES);
    let mut list = match tags.split_last() {
        Some((last, rest)) if !rest.is_empty() && more == 0 => format!("{} and {last}", rest.join(", ")),
        _ => tags.join(", "),
    };
    if more > 0 {
        list.push_str(&format!(" and {more} more"));
    }
    format!(
        "{list} {verb} {}; give replace_with, or choose another type for {} first.",
        crate::cables::clip(name),
        if verb == "uses" { "it" } else { "them" }
    )
}

/// "X is used by 3 pages and the page type Power; give replace_with.": what uses frame style `id`, called `name`, for a refusal.
fn frame_users(doc: &Document, id: &StyleRef, name: &str) -> String {
    use ecad_model::document::sheet::{frame_style, title_block_style};
    let pages = doc.page_order().iter().filter(|p| frame_style(doc, **p) == *id || title_block_style(doc, **p) == *id).count();
    let types: Vec<String> = styles::page::types_with_frame(doc, id).into_iter().map(|r| r.name).collect();
    let pages = (pages > 0).then(|| format!("{pages} {}", if pages == 1 { "page" } else { "pages" }));
    let types = (!types.is_empty()).then(|| format!("the page type{} {}", if types.len() == 1 { "" } else { "s" }, types.join(", ")));
    let [project, standard] = styles::page::frame_choosers(doc, id);
    let project = project.then(|| "the project's own sheet".to_string());
    let standard = standard.then(|| "the standard".to_string());
    let who: Vec<String> = pages.into_iter().chain(types).chain(project).chain(standard).collect();
    let who = if who.is_empty() { "the project".to_string() } else { who.join(" and ") };
    format!("{name} is used by {who}; give replace_with.")
}

/// Most cables a refusal names by tag.
const NAMED_CABLES: usize = 8;

/// "4 devices use X" or "The project uses X": who uses a style, for a refusal.
fn who_uses(users: &[(&'static str, ObjectRef)], boxes: usize) -> (String, &'static str) {
    let n = users.len() + boxes;
    let who = if n == 0 { "The project".to_string() } else { users_words(users, boxes) };
    (who, if n <= 1 { "uses" } else { "use" })
}

// ---------------------------------------------------------------------------------------------
// standard

/// The header line's counts: the standard's values and styles.
pub fn standard_counts(doc: &Document) -> (usize, usize) {
    doc.company().map_or((0, 0), |s| (s.values.len(), s.styles.values().map(|m| m.len()).sum()))
}

/// What a `standard` call does.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum StandardChange {
    /// Make a standard with this name, on the one that is picked.
    New(String),
    /// Rename the standard.
    Rename(String),
    /// Take another project's standard in place of this one's: its layers as the caller read them, the company's first.
    Copy(Vec<(LibraryId, Library)>),
    /// Back to the standard it stands on; the users of a standard-only style move to the style named per catalogue.
    Remove(BTreeMap<String, String>),
}

/// What a `standard` call records and says.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StandardPlan {
    pub ops: Vec<Op>,
    pub label: String,
    pub message: String,
}

/// The ops that pick `to` as the standard and take library `gone` out of the project. Undo puts it back as it was.
fn leave(doc: &Document, gone: LibraryId, to: Option<LibraryId>) -> Vec<Op> {
    let before = doc.libraries().get(&gone).cloned().map(Box::new);
    vec![Op::SetStandard { before: doc.standard(), after: to }, Op::SetLibrary { id: gone, before, after: None }]
}

/// A standard name as given, checked.
fn standard_text(name: &str) -> Result<StyleName, CmdError> {
    StyleName::new(name).map_err(|e| CmdError::refused(format!("A standard's name: {e}.")))
}

fn standard_name(name: &str) -> Result<&str, CmdError> {
    Some(name.trim()).filter(|n| is_name(n)).ok_or(CmdError::refused(NEEDS_NAME))
}

/// A `standard` change: `None` when a rename keeps the name.
///
/// # Errors
/// A name that does not read, a second standard, no standard to rename or remove, or a user of
/// a standard-only style with no (or no valid) replacement.
pub(crate) fn plan_standard(
    doc: &Document, registry: &Registry, ids: &mut IdAllocator, change: StandardChange,
) -> Result<Option<StandardPlan>, CmdError> {
    let plan = |ops, label, message| Ok(Some(StandardPlan { ops, label, message }));
    match change {
        StandardChange::New(name) => {
            let name = standard_name(&name)?;
            if let Some((_, s)) = doc.company_library() {
                return Err(CmdError::refused(format!("This project already has a standard ({}). Rename it, or take it off first.", s.name)));
            }
            let text = standard_text(name)?;
            let mut ops = Vec::new();
            let mut on_name = picked_name(doc);
            let on = match doc.standard() {
                Some(id) => id,
                None => {
                    let of_program = crate::libraries::of_program(registry)?;
                    ops = crate::libraries::taking(doc, &of_program);
                    let (id, l) = of_program.first().ok_or(CmdError::refused(STANDARD_FIRST))?;
                    on_name = l.name.to_string();
                    *id
                }
            };
            let id: LibraryId = ids.fresh();
            ops.push(Op::SetLibrary { id, before: None, after: Some(Box::new(Library::company(text, on))) });
            ops.push(Op::SetStandard { before: Some(on), after: Some(id) });
            plan(ops, format!("Make standard {name}"), format!("Made standard {name}, based on {on_name}."))
        }
        StandardChange::Rename(name) => {
            let name = standard_name(&name)?;
            let (id, cur) = doc.company_library().ok_or(CmdError::refused(STANDARD_FIRST))?;
            if cur.name.as_str() == name {
                return Ok(None);
            }
            let after = Library { name: standard_text(name)?, ..cur.clone() };
            plan(
                vec![Op::SetLibrary { id, before: Some(Box::new(cur.clone())), after: Some(Box::new(after)) }],
                format!("Rename standard {name}"),
                format!("Renamed the standard {name}."),
            )
        }
        StandardChange::Copy(mut layers) => {
            let kept: Vec<LibraryId> = layers.iter().map(|(id, _)| *id).collect();
            let Some((id, src)) = layers.first_mut() else { return Err(CmdError::refused(NOTHING_TO_COPY)) };
            let id = *id;
            if let Some(copy) = &mut src.copy {
                // The other project's pictures stay there: the company's logo is that which this project has.
                let here = |i: Option<ecad_model::ImageId>| i.filter(|i| doc.images().contains_key(i));
                let held = doc.company().map_or((None, None), |c| (c.logo, c.logo_black));
                (copy.logo, copy.logo_black) = if here(copy.logo).is_some() { (copy.logo, here(copy.logo_black)) } else { held };
                for styles in copy.styles.values_mut() {
                    *styles = std::mem::take(styles).into_iter().take(MAX_STYLES_PER_CATALOGUE).collect();
                }
            }
            let counts = src.copy.as_ref().map_or((0, 0), |c| (c.values.len(), c.styles.values().map(|m| m.len()).sum::<usize>()));
            let name = src.name.clone();
            let mut ops = Vec::new();
            // The layers below stay as the project has them; only the company's own is another one.
            for (below, library) in layers.iter().skip(1).rev().filter(|(l, _)| !doc.libraries().contains_key(l)) {
                ops.push(Op::SetLibrary { id: *below, before: None, after: Some(Box::new(library.clone())) });
            }
            let before = doc.libraries().get(&id).cloned().map(Box::new);
            let after = layers.into_iter().next().map(|(_, l)| Box::new(l));
            if before != after {
                ops.push(Op::SetLibrary { id, before, after });
            }
            if doc.standard() != Some(id) {
                ops.push(Op::SetStandard { before: doc.standard(), after: Some(id) });
            }
            // What was a layer before and is none now goes.
            ops.extend(crate::libraries::leaving(doc, |l| kept.contains(l)));
            if ops.is_empty() {
                return Ok(None);
            }
            let (v, n) = counts;
            plan(ops, format!("Copy standard {name}"), format!("Copied standard {name} ({v} values, {n} styles). Your project values stay."))
        }
        StandardChange::Remove(replace_with) => {
            let (id, cur) = doc.company_library().ok_or(CmdError::refused(STANDARD_FIRST))?;
            let (name, on) = (cur.name.clone(), cur.stands_on);
            let mut ops = Vec::new();
            // Explicit users of a standard-only own style need a replacement.
            for cat in registry.catalogues() {
                for (id, _) in ecad_model::registry::styles::records(doc, StyleLayer::Standard, cat.catalogue) {
                    if cat.builtin(id).is_some() || ecad_model::registry::styles::record(doc, StyleLayer::Project, cat.catalogue, id).is_some() {
                        continue;
                    }
                    let users = styles::explicit_users(doc, cat, id);
                    let boxes = styles::box_users(doc, cat.catalogue, id).len();
                    if users.is_empty() && boxes == 0 && !chosen_by_levels(doc, cat, id) {
                        continue;
                    }
                    let Some(w) = replace_with.get(ecad_model::Word::word(cat.catalogue)) else {
                        let (who, verb) = who_uses(&users, boxes);
                        return Err(CmdError::refused(format!(
                            "{who} {verb} {}, which only the standard has; give replace_with {{\"{}\": style}}.",
                            ecad_model::registry::styles::name(doc, cat, id),
                            cat.catalogue
                        )));
                    };
                    let to = styles::find(doc, cat, w)?;
                    let standard_only =
                        cat.builtin(&to).is_none() && ecad_model::registry::styles::record(doc, StyleLayer::Project, cat.catalogue, &to).is_none();
                    if standard_only {
                        return Err(CmdError::refused(format!(
                            "{} is the standard's too; replace it with a built-in or a project style.",
                            ecad_model::registry::styles::name(doc, cat, &to)
                        )));
                    }
                    ops.extend(rewrite_users(doc, cat, id, &to));
                }
            }
            let (v, n) = standard_counts(doc);
            // The rewrites above may change the standard's own values: clear from the state after them.
            let mut after = doc.clone();
            for op in &ops {
                op.apply(&mut after)?;
            }
            ops.extend(leave(&after, id, on));
            let below = picked_name(doc);
            let label = format!("Back to {below} from {name}");
            plan(ops, label, format!("{v} values and {n} styles went back to {below}; project values stay."))
        }
    }
}

// ---------------------------------------------------------------------------------------------
// setstyle

/// A `setstyle` call, as given (names trimmed by the rule).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct StyleEdit {
    /// Make a new style called `name`.
    pub new: bool,
    /// The style's ID (a built-in word or `#<32 hex>`).
    pub id: Option<String>,
    /// The style's name (the new style's, with `new`).
    pub name: Option<String>,
    /// The style a new one copies (default: the catalogue's first built-in; a wire type starts empty).
    pub copy_of: Option<String>,
    /// A new name.
    pub rename: Option<String>,
    /// The fields to set.
    pub fields: Vec<(String, FieldInput)>,
    /// The project (default) or its standard.
    pub layer: Option<StyleLayer>,
}

/// What a `setstyle` call records.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StylePlan {
    /// Empty when everything is already so.
    pub ops: Vec<Op>,
    /// The style written.
    pub id: StyleRef,
    /// "Text style Tag: colour none → RD".
    pub label: String,
}

/// A `setstyle` change: a new style, or a style's fields and name.
///
/// # Errors
/// A layer, field or name that does not read, a name another style has, a built-in renamed,
/// no style named, nothing to change, or a record the catalogue refuses.
pub(crate) fn plan_style(doc: &Document, ids: &mut IdAllocator, cat: &Catalogue, edit: StyleEdit) -> Result<StylePlan, CmdError> {
    let trim = |t: &Option<String>| t.as_deref().map(str::trim).map(str::to_string);
    let (name, rename, copy_of) = (trim(&edit.name), trim(&edit.rename), trim(&edit.copy_of));
    let layer = layer(doc, edit.layer)?;
    let fields = fields(doc, cat, edit.fields)?;
    if edit.new {
        let name = name.filter(|n| is_name(n)).ok_or(CmdError::refused(STYLE_NEEDS_NAME))?;
        if styles::custom::offered(cat) && styles::custom::is_word(&name) {
            return Err(CmdError::refused(super::custom::RESERVED));
        }
        if !ecad_model::registry::styles::called(doc, cat, &name).is_empty() {
            return Err(CmdError::in_use(name.to_string(), format!("A {} is already called {name:?}; choose another name.", cat.one.to_lowercase())));
        }
        // A catalogue with no built-in styles (cable types, rating tables) starts an
        // empty style, and so does a wire type: the figures, the maker and the part numbers of another are not its own.
        let from = match copy_of {
            Some(t) => Some(styles::find(doc, cat, &t)?),
            None if cat.catalogue == ecad_model::StyleCatalogue::Wire => None,
            None => cat.builtins.first().map(|b| StyleRef::Builtin(b.id.to_string())),
        };
        let id = StyleRef::Own(ids.fresh::<u128>());
        let mut copied: Vec<(String, Option<String>)> = Vec::new();
        for f in cat.fields {
            let Some(from) = &from else { break };
            let v = ecad_model::registry::styles::field(doc, cat, from, f, None).text();
            if !v.is_empty() {
                copied.push((f.key.to_string(), Some(v)));
            }
        }
        copied.extend(fields.iter().cloned());
        // A cable type whose name says its cores (`H07RN-F 4G1.5`) starts with them.
        let cores = crate::styles::cable::TYPE_CORES;
        if cat.catalogue == ecad_model::StyleCatalogue::Cable
            && !copied.iter().any(|(k, _)| k == cores)
            && let Some(offer) = crate::cables::cores::type_offer(&name)
        {
            copied.push((cores.to_string(), Some(crate::cables::cores::offer_record(&offer))));
        }
        // A saved connector type has no fields of its own to copy: the whole of it is taken.
        let whole = from
            .as_ref()
            .and_then(|from| crate::connectors::saved::get(doc, from))
            .filter(|_| cat.catalogue == ecad_model::StyleCatalogue::Connector);
        let whole = whole
            .map(|c| ecad_model::objects::styles::StyleRecord::new(&name, ecad_model::objects::styles::StyleBody::Connector(Box::new(c.clone()))));
        // Nor are a wire type's sizes a field.
        let sizes = from.as_ref().filter(|_| cat.catalogue == ecad_model::StyleCatalogue::Wire).map(|from| styles::wire::size_lines(doc, from));
        let sizes = sizes.and_then(|l| ecad_model::objects::styles::wire_sizes::WireSizes::try_from(l).ok()).map(|sizes| {
            let body = ecad_model::objects::styles::WireType { sizes, ..Default::default() };
            ecad_model::objects::styles::StyleRecord::new(&name, ecad_model::objects::styles::StyleBody::Wire(body))
        });
        let whole = whole.or(sizes);
        let rec = styles::with_fields(cat, whole.as_ref(), Some(&name), &copied)?;
        styles::check_record(doc, cat, &id, layer, &rec)?;
        let op = Op::SetStyle { layer, catalogue: cat.catalogue, id: id.clone(), before: None, after: Some(rec) };
        return Ok(StylePlan { ops: vec![op], id, label: format!("New {} {name}", cat.one.to_lowercase()) });
    }
    let id = target(doc, cat, edit.id.as_deref(), name.as_deref())?;
    let rename = rename.as_deref();
    if let Some(n) = rename {
        if !is_name(n) {
            return Err(CmdError::refused(STYLE_NEEDS_NAME));
        }
        if styles::custom::offered(cat) && styles::custom::is_word(n) {
            return Err(CmdError::refused(super::custom::RESERVED));
        }
        if id.is_builtin() {
            return Err(CmdError::refused("A built-in style keeps its name; make a new style from it (`new`, `copy_of`) instead."));
        }
        if ecad_model::registry::styles::rows(doc, cat).iter().any(|r| r.id != id && r.name.eq_ignore_ascii_case(n)) {
            return Err(CmdError::in_use(n.to_string(), format!("A {} is already called {n:?}; choose another name.", cat.one.to_lowercase())));
        }
    }
    if rename.is_none() && fields.is_empty() {
        return Err(CmdError::input("Give `fields` to set, `rename`, or `new: true`."));
    }
    // A rename goes to the layer holding the style's name.
    let name_layer = if ecad_model::registry::styles::record(doc, StyleLayer::Standard, cat.catalogue, &id).is_some_and(|r| r.name.is_some()) {
        StyleLayer::Standard
    } else {
        StyleLayer::Project
    };
    let mut ops: Vec<Op> = Vec::new();
    for l in [StyleLayer::Standard, StyleLayer::Project] {
        let f: Vec<(String, Option<String>)> = if l == layer { fields.clone() } else { Vec::new() };
        let n = rename.filter(|_| l == name_layer);
        if f.is_empty() && n.is_none() {
            continue;
        }
        let before = ecad_model::registry::styles::record(doc, l, cat.catalogue, &id).cloned();
        let rec = styles::with_fields(cat, before.as_ref(), n, &f)?;
        // A built-in's override with nothing left is no record; an own style keeps its named
        // record.
        let keep = !rec.body.is_empty() || rec.name.is_some();
        let after = keep.then_some(rec);
        if let Some(r) = &after {
            styles::check_record(doc, cat, &id, l, r)?;
        }
        if after != before {
            ops.push(Op::SetStyle { layer: l, catalogue: cat.catalogue, id: id.clone(), before, after });
        }
    }
    // History names the style and the fields that changed
    // (`Text style Tag: colour none → RD`).
    let changes: Vec<String> = fields
        .iter()
        .map(|(k, v)| {
            let was = ecad_model::registry::styles::field_of(doc, cat, &id, k, None).map(|r| r.text()).unwrap_or_default();
            format!("{k} {was} → {}", v.as_deref().unwrap_or("(reset)"))
        })
        .collect();
    let name = rename.map_or_else(|| ecad_model::registry::styles::name(doc, cat, &id), str::to_string);
    let label = if changes.is_empty() { format!("{} {name}", cat.one) } else { format!("{} {name}: {}", cat.one, changes.join(", ")) };
    // A whole part typed at once says how many fields changed, where naming each is too long to keep.
    let label = if label.chars().count() > ecad_model::MAX_TX_LABEL { format!("{} {name}: {} fields", cat.one, changes.len()) } else { label };
    Ok(StylePlan { ops, id, label })
}

// ---------------------------------------------------------------------------------------------
// deletestyle

/// What a `deletestyle` call records and says.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DeletePlan {
    pub ops: Vec<Op>,
    /// The style deleted.
    pub id: StyleRef,
    /// Its name.
    pub name: String,
    /// How many explicit users moved.
    pub moved: usize,
}

/// The project's settings with each potential that takes wire type `from` taking `to`, and the potentials' names.
fn potentials_given(doc: &Document, from: &StyleRef, to: Option<&StyleRef>) -> (ecad_model::ProjectSettings, Vec<String>) {
    let mut after = doc.settings().clone();
    let mut names = Vec::new();
    for p in after.wiring.potentials.iter_mut().filter(|p| p.wire_type.as_ref() == Some(from)) {
        p.wire_type = to.cloned();
        names.push(p.name.to_string());
    }
    (after, names)
}

/// Delete own style `id`; its users move to `replace_with`. The accessories of a part type may be left without: they keep
/// its name ([`styles::parttype::follow`]).
///
/// # Errors
/// A built-in style, or a used style with no (or the same) replacement.
pub(crate) fn plan_delete(doc: &Document, cat: &Catalogue, id: StyleRef, replace_with: Option<&str>) -> Result<DeletePlan, CmdError> {
    if id.is_builtin() {
        return Err(CmdError::refused(BUILTIN_KEPT));
    }
    let name = ecad_model::registry::styles::name(doc, cat, &id);
    let users = styles::explicit_users(doc, cat, &id);
    let boxes = styles::box_users(doc, cat.catalogue, &id).len();
    // A potential takes a wire type for the wires on it.
    let potentials = if cat.catalogue == ecad_model::StyleCatalogue::Wire { potentials_given(doc, &id, None).1 } else { Vec::new() };
    let mut ops = Vec::new();
    let keeps_name = cat.catalogue == ecad_model::StyleCatalogue::PartType && replace_with.is_none();
    let framed = if cat.catalogue == ecad_model::StyleCatalogue::Frame { styles::page::move_frame(doc, &id, &id).len() } else { 0 };
    let used = users.len() + boxes + framed + potentials.len();
    if !keeps_name && (used > 0 || chosen_by_levels(doc, cat, &id)) {
        let Some(w) = replace_with.map(str::trim) else {
            // A cable type in use names its cables.
            if cat.catalogue == ecad_model::StyleCatalogue::Cable {
                return Err(CmdError::refused(cables_using(doc, &users, &name)));
            }
            if cat.catalogue == ecad_model::StyleCatalogue::Frame {
                return Err(CmdError::refused(frame_users(doc, &id, &name)));
            }
            if users.is_empty() && !potentials.is_empty() {
                let who = if potentials.len() == 1 { "Potential" } else { "Potentials" };
                let takes = if potentials.len() == 1 { "takes" } else { "take" };
                return Err(CmdError::refused(format!("{who} {} {takes} {name}; give replace_with.", potentials.join(", "))));
            }
            let (who, verb) = who_uses(&users, boxes);
            return Err(CmdError::refused(format!("{who} {verb} {name}; give replace_with.")));
        };
        let to = styles::find(doc, cat, w)?;
        if to == id {
            return Err(CmdError::refused("replace_with must be another style."));
        }
        ops.extend(rewrite_users(doc, cat, &id, &to));
        if !potentials.is_empty() {
            ops.push(Op::SetProjectSettings { before: doc.settings().clone(), after: potentials_given(doc, &id, Some(&to)).0 });
        }
    }
    for l in [StyleLayer::Project, StyleLayer::Standard] {
        if let Some(r) = ecad_model::objects::styles::record(doc, l, cat.catalogue, &id) {
            ops.push(Op::SetStyle { layer: l, catalogue: cat.catalogue, id: id.clone(), before: Some(r.clone()), after: None });
        }
    }
    Ok(DeletePlan { ops, id, name, moved: if keeps_name { 0 } else { used } })
}

// ---------------------------------------------------------------------------------------------
// promote

/// The registry entry `promote {key}` names.
///
/// # Errors
/// No default has that key.
pub(crate) fn promote_entry(registry: &Registry, key: &str) -> Result<&'static Entry, CmdError> {
    registry.find(key).ok_or_else(|| CmdError::not_found("default", format!("No default \"{key}\".")))
}

/// The project's standard, which a promotion needs.
///
/// # Errors
/// The project has no standard of its own.
pub(crate) fn needs_standard(doc: &Document) -> Result<&LayerCopy, CmdError> {
    doc.company().ok_or(CmdError::refused(STANDARD_FIRST))
}

/// The ops moving the project's own value of `entry` to the standard, before the project's value
/// is reset, and that value as text. The caller checks first that the entry may
/// be set at standard level.
///
/// # Errors
/// No standard, no project value of its own, or a standard saying something else.
pub(crate) fn promote_value(doc: &Document, entry: &Entry) -> Result<(Vec<Op>, String), CmdError> {
    let std = needs_standard(doc)?;
    let key = entry.key;
    let r = ecad_model::registry::resolve(doc, entry, ecad_model::registry::Scope::project());
    if r.from != ecad_model::registry::Source::Project {
        return Err(CmdError::refused(format!("The project has no value of its own for `{key}` to promote.")));
    }
    let text = r.text();
    if let Some(v) = std.values.get(key).filter(|v| entry.parse_in(doc, v).is_some_and(|x| x != r.value)) {
        return Err(CmdError::refused(format!("The standard says {v}; use setdefault level standard to change it.")));
    }
    let mut ops = Vec::new();
    let before = std.values.get(key).cloned();
    if before.as_deref() != Some(text.as_str()) {
        ops.push(Op::SetProperty { object: ObjectRef::Standard, key: key.to_string(), before, after: Some(text.clone()) });
    }
    Ok((ops, text))
}

/// The ops moving project-only style `id` to the standard, and its name.
///
/// # Errors
/// No standard, a built-in style, a style already in the standard, or not a project style.
pub(crate) fn plan_promote_style(doc: &Document, cat: &Catalogue, id: &StyleRef) -> Result<(Vec<Op>, String), CmdError> {
    if id.is_builtin() {
        return Err(CmdError::refused(
            "A built-in style is in every standard; set its fields at standard level instead (setstyle … layer: \"standard\").",
        ));
    }
    if ecad_model::registry::styles::is_custom(doc, cat, id) {
        return Err(CmdError::refused("These are one object's own values; save them as a type first (`customtype` with `save_as`)."));
    }
    if ecad_model::registry::styles::record(doc, StyleLayer::Standard, cat.catalogue, id).is_some() {
        return Err(CmdError::refused(format!("{} is already in the standard.", ecad_model::registry::styles::name(doc, cat, id))));
    }
    let rec = ecad_model::registry::styles::record(doc, StyleLayer::Project, cat.catalogue, id)
        .cloned()
        .ok_or(CmdError::refused("Only a project style can be promoted."))?;
    let name = ecad_model::registry::styles::name(doc, cat, id);
    let ops = vec![
        Op::SetStyle { layer: StyleLayer::Project, catalogue: cat.catalogue, id: id.clone(), before: Some(rec.clone()), after: None },
        Op::SetStyle { layer: StyleLayer::Standard, catalogue: cat.catalogue, id: id.clone(), before: None, after: Some(rec) },
    ];
    Ok((ops, name))
}

/// The project's standard as `standard` answers it: its own, or the one picked from the libraries.
///
/// The two shapes keep the keys agents have always read, so they are told apart by their keys, not by a
/// tag: untagged, `Own` tried first.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(untagged)]
pub enum StandardInfo {
    /// A standard of its own.
    Own {
        /// Its name.
        name: String,
        /// Its id.
        id: LibraryId,
        /// The library it stands on.
        stands_on: Option<LibraryId>,
        /// How many default values it sets.
        values: usize,
        /// How many styles it has, per catalogue.
        styles: BTreeMap<String, usize>,
    },
    /// One of a library: the project has none of its own.
    Picked {
        /// Its name.
        name: String,
        /// Its id.
        id: Option<LibraryId>,
    },
}

/// The standard as `standard {}` returns it.
pub(crate) fn standard_info(doc: &Document) -> StandardInfo {
    match doc.company_library().and_then(|(id, l)| Some((id, l, l.copy.as_ref()?))) {
        None => StandardInfo::Picked { name: picked_name(doc), id: doc.standard() },
        Some((id, l, s)) => StandardInfo::Own {
            name: l.name.to_string(),
            id,
            stands_on: l.stands_on,
            values: s.values.len(),
            styles: s.styles.iter().map(|(c, m)| (c.to_string(), m.len())).collect(),
        },
    }
}

/// A style field's value and the level it came from.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct StyleFieldValue {
    /// Its value.
    pub value: RegistryValue,
    /// The level it came from.
    pub from: String,
}

/// How many objects use a style.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct StyleUsers {
    /// The objects that name it.
    pub explicit: usize,
    /// The objects that take it by default.
    pub implicit: usize,
}

/// One style as `styles` lists it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct StyleRow {
    /// Its catalogue.
    pub catalogue: StyleCatalogue,
    /// Its id (a built-in word or `#<32 hex>`).
    pub id: String,
    /// Its name.
    pub name: String,
    /// The layer it lives in (`builtin`, `standard`, `project`).
    pub layer: String,
    /// Each field's value, by key.
    pub fields: BTreeMap<String, StyleFieldValue>,
    /// A wire type's sizes, thinnest first: each with its colours, their part numbers and its figures (`wiresize` sets one).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sizes: Vec<serde_json::Value>,
    /// Whether the project overrides a standard style of this id.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub overridden: bool,
    /// How many objects use it, when asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub users: Option<StyleUsers>,
    /// After `setstyle`: whether anything changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed: Option<bool>,
}

/// One style as `styles` returns it.
pub fn style_row(doc: &Document, cat: &Catalogue, row: &ecad_model::registry::styles::Row, users: bool) -> StyleRow {
    let fields = cat
        .fields
        .iter()
        .map(|f| {
            let r = ecad_model::registry::styles::field(doc, cat, &row.id, f, None);
            (f.key.to_string(), StyleFieldValue { value: registry_value(&r), from: r.from.as_str().to_string() })
        })
        .collect();
    // A record holds only its catalogue's typed fields; none is unknown.
    let users = users.then(|| {
        let c = styles::users(doc, cat, &row.id);
        StyleUsers { explicit: c.explicit, implicit: c.implicit }
    });
    StyleRow {
        catalogue: cat.catalogue,
        id: row.id.text(),
        name: row.name.to_string(),
        layer: row.layer.word().to_string(),
        fields,
        sizes: if cat.catalogue == ecad_model::StyleCatalogue::Wire {
            styles::wire::size_lines(doc, &row.id).iter().filter_map(|l| serde_json::to_value(l).ok()).collect()
        } else {
            Vec::new()
        },
        overridden: row.overridden,
        users,
        changed: None,
    }
}

// ---------------------------------------------------------------------------------------------
// The commands (generic: crate::commands::run)

/// Every style, catalogue by catalogue; records of catalogues this build does not know are listed apart. Read
/// only.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct StylesParams {
    /// Only this catalogue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalogue: Option<StyleCatalogue>,
    /// Also count each style's users.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub users: Option<bool>,
}

/// The project's standard. No fields reads it; otherwise the first given of these is done, in one transaction:
/// `new` makes one, `name` renames it, `from` copies the standard of a .ecadproj file, `remove` goes back to the one it stands on
/// (`replace_with` moves the users of standard-only styles).
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct StandardParams {
    /// Make a standard with this name, based on the one that is picked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new: Option<String>,
    /// Rename the standard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Copy the standard of this .ecadproj file (opened read-only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// Back to the standard it is based on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remove: Option<bool>,
    /// With `remove`: the style each catalogue's users of a standard-only style move to,
    /// {catalogue: style}.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replace_with: Option<BTreeMap<String, String>>,
}

/// A new style (`new: true`), or a style's fields and name, by `id` or `name`. One transaction.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetstyleParams {
    /// The catalogue.
    pub catalogue: StyleCatalogue,
    /// The style's ID (a built-in word or `#<32 hex>`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The style's name (with `new`: the new style's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Make a new style called `name`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new: Option<bool>,
    /// The style a new one copies (default: the catalogue's first built-in; a wire type starts empty).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_of: Option<String>,
    /// A new name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rename: Option<String>,
    /// The fields to set: {key: value | null} (null: back to the inherited value).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fields: Option<BTreeMap<String, Option<FieldParam>>>,
    /// Project (default) or standard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<Said<StyleLayer>>,
}

/// Deletes an own style, by `id` or `name`; its users move to `replace_with`.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeletestyleParams {
    /// The catalogue.
    pub catalogue: StyleCatalogue,
    /// The style's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The style's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The style its users move to (its ID or name).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replace_with: Option<String>,
}

/// Moves a project-only style (`{catalogue, id | name}`), or the project's own value of a default (`{key}`), to
/// the standard.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PromoteParams {
    /// A default's key: its project value moves to the standard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// The style's catalogue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalogue: Option<StyleCatalogue>,
    /// The style's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The style's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// A style field's value as typed: text, a number, or a tick.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum FieldParam {
    Flag(bool),
    Text(String),
    Number(Number),
}

impl FieldParam {
    /// A field as typed in a box: a number when it reads as one, else its text.
    pub fn of_text(text: &str) -> FieldParam {
        match text.trim().parse::<f64>().ok().and_then(Number::from_f64) {
            Some(n) => FieldParam::Number(n),
            None => FieldParam::Text(text.to_string()),
        }
    }
}

/// The field inputs of `fields` (null clears a field).
pub fn field_inputs(fields: Option<BTreeMap<String, Option<FieldParam>>>) -> Vec<(String, FieldInput)> {
    let input = |v: Option<FieldParam>| match v {
        None => FieldInput::Clear,
        Some(FieldParam::Flag(on)) => FieldInput::Value(ecad_model::naming::words::flag_word(on).to_string()),
        Some(FieldParam::Text(t)) => FieldInput::Value(t),
        Some(FieldParam::Number(n)) => FieldInput::Value(n.to_string()),
    };
    fields.into_iter().flatten().map(|(k, v)| (k, input(v))).collect()
}

/// What `styles` answers: every style.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct StylesReply {
    /// The styles, catalogue by catalogue.
    pub styles: Vec<StyleRow>,
}

impl Reply for StylesReply {}

/// `styles`: every style.
pub enum Styles {}
impl Request for Styles {
    const ID: &'static str = "styles";
    type Params = StylesParams;
    type Reply = StylesReply;
}

impl Generic for Styles {
    const TITLE: &'static str = "Styles";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn check(p: &StylesParams, registry: &Registry) -> Result<(), CmdError> {
        p.catalogue.map(|c| catalogue(registry, c)).transpose().map(|_| ())
    }

    fn run(p: StylesParams, cx: &mut Cx<'_>) -> Result<Outcome<StylesReply>, CmdError> {
        let only = p.catalogue.map(|c| catalogue(cx.registry, c)).transpose()?;
        let users = p.users.unwrap_or(false);
        let doc = cx.doc;
        let mut styles = Vec::new();
        for cat in cx.registry.catalogues().filter(|c| only.is_none_or(|o| o.catalogue == c.catalogue)) {
            for row in ecad_model::registry::styles::rows(doc, cat) {
                styles.push(style_row(doc, cat, &row, users));
            }
        }
        Ok(Outcome::answer(StylesReply { styles }))
    }
}

/// What `standard` answers: the standard when it only reads, else whether it changed with the standard
/// after.
///
/// The two shapes keep the keys agents have always read: untagged, `Changed` tried first.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(untagged)]
pub enum StandardReply {
    /// A change was asked for.
    Changed {
        /// Whether anything changed.
        changed: bool,
        /// What was done, in words (absent when nothing changed).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message: Option<String>,
        /// The standard after.
        standard: StandardInfo,
    },
    /// Only read.
    Read(StandardInfo),
}

impl Reply for StandardReply {}

/// `standard`: the project's standard.
pub enum Standard {}
impl Request for Standard {
    const ID: &'static str = "standard";
    type Params = StandardParams;
    type Reply = StandardReply;
}

impl Generic for Standard {
    const TITLE: &'static str = "Standard";
    const PAGES: Pages = Pages::ReadAnywhere;
    const IO: Io = Io { reads: &[("from", Read::Standard)], writes: &[] };

    fn run(p: StandardParams, cx: &mut Cx<'_>) -> Result<Outcome<StandardReply>, CmdError> {
        if p.new.is_none() && p.name.is_none() && p.from.is_none() && p.remove.is_none() {
            return Ok(Outcome::answer(StandardReply::Read(standard_info(cx.doc))));
        }
        // The engine read the other project before this one was taken; that file is never changed.
        let from = match p.from {
            None => None,
            Some(_) => match cx.read.get("from") {
                Some(Ok(Got::Standard(s))) => Some(s.clone()),
                Some(Err(e)) => return Err(CmdError::refused(e.0.clone())),
                Some(Ok(Got::Bytes(_))) | None => return Err(CmdError::refused("`from` could not be read")),
            },
        };
        let change = match (p.new, p.name, from) {
            (Some(n), _, _) => StandardChange::New(n),
            (None, Some(n), _) => StandardChange::Rename(n),
            (None, None, Some(src)) => StandardChange::Copy(src),
            (None, None, None) => StandardChange::Remove(p.replace_with.unwrap_or_default()),
        };
        let Some(mut plan) = plan_standard(cx.doc, cx.registry, cx.ids, change)? else {
            return Ok(Outcome::answer(StandardReply::Changed { changed: false, message: None, standard: standard_info(cx.doc) }));
        };
        // The standard may carry the incoming supply.
        crate::wires::incoming::follow(cx.doc, &mut plan.ops)?;
        let message = plan.message;
        Ok(Outcome::edit_then(plan.label, plan.ops, move |doc| StandardReply::Changed {
            changed: true,
            message: Some(message),
            standard: standard_info(doc),
        }))
    }
}

/// `setstyle`: a new style, or a style's fields and name.
pub enum Setstyle {}
impl Request for Setstyle {
    const ID: &'static str = "setstyle";
    type Params = SetstyleParams;
    type Reply = StyleRow;
}

impl Reply for StyleRow {}

impl Generic for Setstyle {
    const TITLE: &'static str = "Set Style";

    fn check(p: &SetstyleParams, registry: &Registry) -> Result<(), CmdError> {
        catalogue(registry, p.catalogue).map(|_| ())
    }

    fn run(p: SetstyleParams, cx: &mut Cx<'_>) -> Result<Outcome<StyleRow>, CmdError> {
        let cat = catalogue(cx.registry, p.catalogue)?;
        let edit = StyleEdit {
            new: p.new == Some(true),
            id: p.id,
            name: p.name,
            copy_of: p.copy_of,
            rename: p.rename,
            fields: field_inputs(p.fields),
            layer: p.layer.map(|l| l.0),
        };
        let plan = plan_style(cx.doc, cx.ids, cat, edit)?;
        let changed = !plan.ops.is_empty();
        let id = plan.id;
        Ok(Outcome::edit_then(plan.label, plan.ops, move |doc| {
            let row = ecad_model::registry::styles::row(doc, cat, &id).unwrap_or_else(|| ecad_model::registry::styles::Row {
                id: id.clone(),
                name: ecad_model::registry::styles::name(doc, cat, &id),
                layer: Layer::Project,
                overridden: false,
            });
            StyleRow { changed: Some(changed), ..style_row(doc, cat, &row, false) }
        }))
    }
}

/// What `deletestyle` answers: the style deleted and how many users moved.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct DeletestyleReply {
    /// Always true.
    pub changed: bool,
    /// The style's id.
    pub deleted: String,
    /// How many users moved to the replacement.
    pub moved: usize,
    /// What was done, in words.
    pub message: String,
    /// What a wire type replaced at a potential does to the wires that take it, for each potential.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rewired: Vec<crate::wires::followed::PotentialRewired>,
}

impl Reply for DeletestyleReply {}

/// `deletestyle`: an own style deleted.
pub enum Deletestyle {}
impl Request for Deletestyle {
    const ID: &'static str = "deletestyle";
    type Params = DeletestyleParams;
    type Reply = DeletestyleReply;
}

impl Generic for Deletestyle {
    const TITLE: &'static str = "Delete Style";

    fn check(p: &DeletestyleParams, registry: &Registry) -> Result<(), CmdError> {
        catalogue(registry, p.catalogue).map(|_| ())
    }

    fn run(p: DeletestyleParams, cx: &mut Cx<'_>) -> Result<Outcome<DeletestyleReply>, CmdError> {
        let cat = catalogue(cx.registry, p.catalogue)?;
        let doc = cx.doc;
        let id = target(doc, cat, p.id.as_deref(), p.name.as_deref())?;
        let plan = plan_delete(doc, cat, id, p.replace_with.as_deref())?;
        let label = format!("Delete {} {}", cat.one.to_lowercase(), plan.name);
        let rewiring = plan.ops.iter().find_map(|op| match op {
            Op::SetProjectSettings { after, .. } => cx.derived.before_rewiring(doc, after),
            _ => None,
        });
        let (deleted, moved, message) = (plan.id.text(), plan.moved, format!("Deleted {}.", plan.name));
        Ok(Outcome::edit_then(label, plan.ops, move |doc| {
            let rewired = rewiring.map(|r| r.rewired(doc)).unwrap_or_default();
            DeletestyleReply { changed: true, deleted, moved, message, rewired }
        }))
    }
}

/// What `promote` answers: the default's key and value, or the style moved.
///
/// The two shapes keep the keys agents have always read: untagged, told apart by `key` or `id`.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(untagged)]
pub enum PromoteReply {
    /// A default's project value moved to the standard.
    Default {
        /// Always true.
        changed: bool,
        /// The default's key.
        key: String,
        /// The value now in the standard.
        value: String,
    },
    /// A project-only style moved to the standard.
    Style {
        /// Always true.
        changed: bool,
        /// The style's id.
        id: String,
        /// What was done, in words.
        message: String,
    },
}

impl Reply for PromoteReply {}

/// `promote`: a project-only style, or a default's project value, moved to the standard.
pub enum Promote {}
impl Request for Promote {
    const ID: &'static str = "promote";
    type Params = PromoteParams;
    type Reply = PromoteReply;
}

impl Generic for Promote {
    const TITLE: &'static str = "Promote to Standard";

    fn check(p: &PromoteParams, registry: &Registry) -> Result<(), CmdError> {
        match p.key.as_deref().map(str::trim) {
            Some(key) => promote_entry(registry, key).map(|_| ()),
            None => required_catalogue(registry, p.catalogue).map(|_| ()),
        }
    }

    fn run(p: PromoteParams, cx: &mut Cx<'_>) -> Result<Outcome<PromoteReply>, CmdError> {
        let doc = cx.doc;
        if let Some(key) = p.key.as_deref().map(str::trim) {
            let entry = promote_entry(cx.registry, key)?;
            needs_standard(doc)?;
            if !entry.allows(ecad_model::registry::Level::Standard) {
                return Err(CmdError::refused(crate::styles::commands::defaults::level_refused(entry, ecad_model::registry::Level::Standard)));
            }
            let (mut ops, text) = promote_value(doc, entry)?;
            ops.extend(crate::styles::commands::defaults::ops(
                doc,
                entry,
                ecad_model::registry::Level::Project,
                crate::styles::commands::defaults::Target::Project,
                None,
            )?);
            let answer = PromoteReply::Default { changed: true, key: entry.key.to_string(), value: text };
            return Ok(Outcome::edit(format!("Promote {}", entry.label), ops, answer));
        }
        let cat = required_catalogue(cx.registry, p.catalogue)?;
        needs_standard(doc)?;
        let id = target(doc, cat, p.id.as_deref(), p.name.as_deref())?;
        let (ops, name) = plan_promote_style(doc, cat, &id)?;
        let answer = PromoteReply::Style { changed: true, id: id.text(), message: format!("{name} is in the standard now.") };
        Ok(Outcome::edit(format!("Promote {name}"), ops, answer))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_is_a_number_when_its_text_is_one() {
        assert_eq!(serde_json::to_value(FieldParam::of_text("1.5")).unwrap(), serde_json::json!(1.5));
        assert_eq!(serde_json::to_value(FieldParam::of_text("H07")).unwrap(), serde_json::json!("H07"));
    }
}
