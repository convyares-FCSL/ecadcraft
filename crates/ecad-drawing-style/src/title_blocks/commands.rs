//! The rules of the title block commands: which frame `titleblock` names, the record a
//! write or a new frame makes, and the checks a body passes. A title block is a `frame` style
//! record with its block as the record's body. The block's layout and drawing are
//! [`crate::title_blocks`]'s. The JSON answers (`titleblocks_json`, `block_json`) take the frame
//! text styles; `titleblocks` and `titleblock` are generic commands, whose runner gives them with
//! this machine's fonts (`Cx::look`), commits the ops and answers.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::document::sheet::{self, FRAME_CATALOGUE, FRAME_SHEET_FIELD, Margins, SheetSpec};
use ecad_model::objects::styles::{StyleBody, StyleLayer, StyleRef, is_name};
use ecad_model::objects::title_block::TitleBlockLayout;
use ecad_model::{Document, IdAllocator, Op, PageId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use ecad_electrical::CmdError;
use ecad_electrical::commands::request::{Reply, Request};
use ecad_electrical::commands::run::{Access, Cx, Generic, Outcome};
use ecad_electrical::styles;
use ecad_electrical::styles::commands::styles::{FieldInput, FieldParam, STYLE_NEEDS_NAME, StyleRow, field_inputs, fields};
use ecad_electrical::title_blocks::bind;
use ecad_model::look::FrameText;

/// Refusals, in words.
pub const BUILTIN_READ_ONLY: &str =
    "Built-in. Duplicate it to make your own (`titleblock {new: {from: \"sheet\", sheet}}`), or replace its block with `body` and `layer`.";
pub const NOT_A_FRAME: &str = "Name a frame: `id` or `name` (`titleblocks` lists them).";
/// A blank block's size (mm).
pub const BLANK_SIZE: (f64, f64) = (180.0, 40.0);

/// The frame catalogue.
fn catalogue() -> &'static ecad_model::registry::styles::Catalogue {
    &crate::catalogues::frame::CATALOGUE
}

/// The frame `id` names, else the one `name` names (trimmed).
///
/// # Errors
/// Neither given, or no such frame.
pub fn frame(doc: &Document, id: Option<&str>, name: Option<&str>) -> Result<StyleRef, CmdError> {
    let t = id.or(name).map(str::trim).ok_or(CmdError::refused(NOT_A_FRAME))?;
    styles::find(doc, &crate::catalogues::frame::CATALOGUE, t)
}

/// The sheet `text` names, else the project's.
///
/// # Errors
/// A sheet that does not read.
pub fn sheet(doc: &Document, text: Option<&str>) -> Result<SheetSpec, CmdError> {
    match text.map(str::trim) {
        Some(t) => Ok(SheetSpec::parse(t)?),
        None => Ok(doc.settings().sheet()),
    }
}

/// The layer that holds own frame `id` (the project's when both do).
pub fn layer_of(doc: &Document, id: &StyleRef) -> Option<StyleLayer> {
    [StyleLayer::Project, StyleLayer::Standard].into_iter().find(|l| ecad_model::registry::styles::record(doc, *l, FRAME_CATALOGUE, id).is_some())
}

/// A body, checked against the title block bounds.
///
/// # Errors
/// A bound broken (an unknown item kind does not read).
pub(crate) fn check_body(l: TitleBlockLayout) -> Result<TitleBlockLayout, CmdError> {
    l.check().map_err(|e| CmdError::refused(e.to_string()))?;
    Ok(l)
}

/// The refusal for a frame name in use.
fn name_taken(n: &str) -> CmdError {
    CmdError::refused(format!("A frame style is already called {n:?}; choose another name."))
}

/// A write to a frame: a new name, fields and a body.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FrameEdit {
    /// The new name (trimmed); the same name is no rename.
    pub rename: Option<String>,
    pub(crate) fields: Vec<(String, FieldInput)>,
    pub body: Option<TitleBlockLayout>,
    /// The layer it is written in; none: the one that has the frame.
    pub layer: Option<StyleLayer>,
}

/// What a `titleblock` write records: one `SetStyle` (none when nothing changes).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct EditPlan {
    pub ops: Vec<Op>,
    pub label: String,
}

/// `titleblock {id | name, name? | rename?, fields?, body?}`: own frame `id` with a new name,
/// fields and body, as one `SetStyle`. With `layer` a built-in frame gets a block there: that of the frame `sheet` is then the one of every
/// frame that has none of its own.
///
/// # Errors
/// A built-in frame with no `layer` or with more than a body, no such own frame, a field or name that does not read, a name in use, or a
/// record the catalogue refuses.
pub(crate) fn plan_edit(doc: &Document, id: &StyleRef, edit: FrameEdit) -> Result<EditPlan, CmdError> {
    let cat = catalogue();
    let layer = match edit.layer {
        Some(l) if id.is_builtin() && edit.rename.is_none() && edit.fields.is_empty() => l,
        _ if id.is_builtin() => return Err(CmdError::refused(BUILTIN_READ_ONLY)),
        given => given.or_else(|| layer_of(doc, id)).ok_or(CmdError::refused(NOT_A_FRAME))?,
    };
    let before = ecad_model::registry::styles::record(doc, layer, FRAME_CATALOGUE, id).cloned();
    let fields = fields(doc, cat, edit.fields)?;
    let current = ecad_model::registry::styles::name(doc, &crate::catalogues::frame::CATALOGUE, id);
    let rename = edit.rename.as_deref().filter(|n| *n != current);
    if let Some(n) = rename {
        if !is_name(n) {
            return Err(CmdError::refused(STYLE_NEEDS_NAME));
        }
        if ecad_model::registry::styles::rows(doc, cat).iter().any(|r| r.id != *id && r.name.eq_ignore_ascii_case(n)) {
            return Err(name_taken(n));
        }
    }
    let mut after = styles::with_fields(&crate::catalogues::frame::CATALOGUE, before.as_ref(), rename, &fields)?;
    if let (Some(b), StyleBody::Frame(f)) = (edit.body, &mut after.body) {
        f.title_block = Some(b);
    }
    styles::check_record(doc, cat, id, layer, &after)?;
    let name = rename.map_or(current, str::to_string);
    let ops = if before.as_ref() == Some(&after) {
        Vec::new()
    } else {
        vec![Op::SetStyle { layer, catalogue: FRAME_CATALOGUE, id: id.clone(), before, after: Some(after) }]
    };
    Ok(EditPlan { ops, label: format!("Title block {name}") })
}

/// The frame a new one starts from: `None` for `blank` (any case), else the frame `from` names
/// (default `sheet`).
///
/// # Errors
/// No such frame.
pub(crate) fn new_source(doc: &Document, from: Option<&str>) -> Result<Option<StyleRef>, CmdError> {
    let from = from.map(str::trim).unwrap_or("sheet");
    if from.eq_ignore_ascii_case("blank") {
        return Ok(None);
    }
    styles::find(doc, &crate::catalogues::frame::CATALOGUE, from).map(Some)
}

/// A new frame's name: the one given, else a unique one from the sheet's size (`A3 title block`,
/// `A3 title block 2`…).
///
/// # Errors
/// A name that does not read, or one in use.
pub(crate) fn new_name(doc: &Document, given: Option<&str>, spec: &SheetSpec) -> Result<String, CmdError> {
    let rows = ecad_model::registry::styles::rows(doc, catalogue());
    match given.map(str::trim) {
        Some(n) if is_name(n) => {
            if rows.iter().any(|r| r.name.eq_ignore_ascii_case(n)) {
                return Err(name_taken(n));
            }
            Ok(n.to_string())
        }
        Some(_) => Err(CmdError::refused(STYLE_NEEDS_NAME)),
        None => {
            let size = ecad_electrical::title_blocks::sheet_name(spec);
            let base = format!("{size} title block");
            let taken: BTreeSet<String> = rows.into_iter().map(|r| r.name.to_lowercase()).collect();
            if !taken.contains(&base.to_lowercase()) {
                return Ok(base);
            }
            Ok((2..10_000).map(|n| format!("{base} {n}")).find(|n| !taken.contains(&n.to_lowercase())).unwrap_or(base))
        }
    }
}

/// A new own frame.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct NewFrame<'a> {
    pub name: String,
    pub spec: SheetSpec,
    pub layer: StyleLayer,
    /// Its block: the source's, as made for the sheet, or a blank one.
    pub layout: TitleBlockLayout,
    /// The frame it copies the fields of.
    pub source: Option<&'a StyleRef>,
}

/// `titleblock {new: {from, sheet, name?, layer?}}`: one `SetStyle` creating the frame, and its
/// id.
///
/// # Errors
/// A record the catalogue refuses.
pub(crate) fn plan_new(doc: &Document, ids: &mut IdAllocator, new: NewFrame<'_>) -> Result<(Vec<Op>, StyleRef), CmdError> {
    let cat = catalogue();
    let mut set: Vec<(String, Option<String>)> = Vec::new();
    if let Some(src) = new.source {
        for f in cat.fields {
            let v = ecad_model::registry::styles::field(doc, cat, src, f, None).text();
            if !v.is_empty() {
                set.push((f.key.to_string(), Some(v)));
            }
        }
    }
    set.push((FRAME_SHEET_FIELD.into(), Some(new.spec.text())));
    set.push(("block".into(), Some("bottom_right".into())));
    let mut rec = styles::with_fields(&crate::catalogues::frame::CATALOGUE, None, Some(&new.name), &set)?;
    if let StyleBody::Frame(f) = &mut rec.body {
        f.title_block = Some(new.layout);
    }
    let id = StyleRef::Own(ids.fresh::<u128>());
    styles::check_record(doc, cat, &id, new.layer, &rec)?;
    let ops = vec![Op::SetStyle { layer: new.layer, catalogue: FRAME_CATALOGUE, id: id.clone(), before: None, after: Some(rec) }];
    Ok((ops, id))
}

/// The pages whose frame is `id`, or whose title block is borrowed from it.
pub fn pages_using(doc: &Document, id: &StyleRef) -> Vec<PageId> {
    doc.page_order().iter().copied().filter(|p| sheet::frame_style(doc, *p) == *id || sheet::title_block_style(doc, *p) == *id).collect()
}

/// The margins of frame `id` (its field, else the default).
fn margins(doc: &Document, id: &StyleRef) -> Margins {
    sheet::frame_margins(doc, id).unwrap_or_default()
}

/// The block frame `id` draws on `spec`, laid out in `text`'s text styles (the engine passes this machine's fonts).
pub fn layout_of(doc: &Document, id: &StyleRef, spec: &SheetSpec, text: &FrameText) -> TitleBlockLayout {
    super::fitted(doc, sheet::frame_block(doc, id).0, sheet::frame_width(spec, &margins(doc, id)), text).layout
}

/// The project keys `layout` reads beyond the built-in five (Settings ▸ Project
/// info lists them).
pub(crate) fn own_keys(layout: &TitleBlockLayout) -> BTreeSet<String> {
    let (keys, _) = bind::keys(layout);
    keys.into_iter().filter(|k| !bind::PROJECT_KEYS.contains(&k.as_str())).collect()
}

/// The sheet frame `id` is drawn for (`page` for the page's own).
fn frame_sheet_text(doc: &Document, id: &StyleRef) -> String {
    sheet::frame_spec(doc, id).map_or_else(|| crate::catalogues::frame::PAGE_SHEET.to_string(), |s| s.text())
}

/// How many objects use a frame.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct FrameUsers {
    /// The pages drawn in it.
    pub pages: usize,
}

/// One frame as `titleblocks` lists it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct TitleBlockRow {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The layer it lives in.
    pub layer: String,
    /// Whether it is built in.
    pub builtin: bool,
    /// The sheet it is drawn for.
    pub sheet: String,
    /// How many items its block has.
    pub items: usize,
    /// Who uses it.
    pub users: FrameUsers,
    /// The project keys its block reads.
    pub keys: Vec<String>,
}

/// One row of `titleblocks`.
fn row_of(doc: &Document, row: &ecad_model::registry::styles::Row) -> TitleBlockRow {
    let layout = sheet::frame_block(doc, &row.id).0;
    TitleBlockRow {
        id: row.id.text(),
        name: row.name.to_string(),
        layer: row.layer.word().to_string(),
        builtin: row.layer == ecad_model::registry::styles::Layer::Builtin,
        sheet: frame_sheet_text(doc, &row.id),
        items: layout.items.len(),
        users: FrameUsers { pages: pages_using(doc, &row.id).len() },
        keys: own_keys(layout).into_iter().collect(),
    }
}

/// What `titleblocks` answers: every frame, and the project keys every frame in use reads.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct TitleblocksReply {
    /// The frames.
    pub title_blocks: Vec<TitleBlockRow>,
    /// The project keys every frame in use reads.
    pub keys: Vec<String>,
}

impl Reply for TitleblocksReply {}

/// What `titleblocks {}` returns: every frame with its sheet, items, users and keys, and the
/// project keys every frame in use reads.
pub(crate) fn titleblocks_reply(doc: &Document) -> TitleblocksReply {
    let title_blocks = ecad_model::registry::styles::rows(doc, &crate::catalogues::frame::CATALOGUE).iter().map(|r| row_of(doc, r)).collect();
    // The project keys every frame in use reads (Settings ▸ Project).
    let mut keys = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for page in doc.page_order() {
        let id = sheet::frame_style(doc, *page);
        if seen.insert(id.text()) {
            keys.extend(own_keys(sheet::frame_block(doc, &id).0));
        }
    }
    TitleblocksReply { title_blocks, keys: keys.into_iter().collect() }
}

/// One frame as `titleblock` answers it: the style, its block, who uses it and the keys it reads.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct TitleBlockReply {
    /// The frame as a style.
    #[serde(flatten)]
    pub style: StyleRow,
    /// Whether it is built in.
    pub builtin: bool,
    /// Its block, as the file stores it (see the file format's title block).
    #[schemars(with = "serde_json::Map<String, serde_json::Value>")]
    pub body: TitleBlockLayout,
    /// The block laid out on the sheet: where its boxes stand there, in millimetres from the block's bottom-left corner.
    #[schemars(with = "serde_json::Map<String, serde_json::Value>")]
    pub drawn: TitleBlockLayout,
    /// Who uses it.
    pub users: FrameUsers,
    /// The project keys its block reads.
    pub keys: Vec<String>,
}

impl Reply for TitleBlockReply {}

/// What `titleblock {id}` returns, the block laid out in `text`'s styles too.
///
/// # Errors
/// `id` is not a frame.
pub(crate) fn block_reply(doc: &Document, id: &StyleRef, spec: &SheetSpec, text: &FrameText) -> Result<TitleBlockReply, CmdError> {
    let cat = &crate::catalogues::frame::CATALOGUE;
    let row = ecad_model::registry::styles::rows(doc, cat).into_iter().find(|r| r.id == *id).ok_or(CmdError::refused(NOT_A_FRAME))?;
    let layout = sheet::frame_block(doc, id).0;
    Ok(TitleBlockReply {
        style: ecad_electrical::styles::commands::styles::style_row(doc, cat, &row, false),
        builtin: row.layer == ecad_model::registry::styles::Layer::Builtin,
        keys: own_keys(layout).into_iter().collect(),
        body: layout.clone(),
        drawn: layout_of(doc, id, spec, text),
        users: FrameUsers { pages: pages_using(doc, id).len() },
    })
}

// ---------------------------------------------------------------------------------------------
// The commands (generic: ecad_electrical::commands::run). `titleblockimport` reads a DXF
// and stays the engine's.

/// Every frame with its sheet, items, users and keys. Read only.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
#[schemars(extend("properties" = {}))]
pub struct TitleblocksParams {}

/// A new own frame.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct NewParams {
    /// The frame it starts from (an id or a name), or "blank" (default "sheet").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The sheet it is drawn for (default the project's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
    /// Its name (default from the sheet's size: "A3 title block").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Project (the default) or standard (when the project has one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<ecad_electrical::commands::input::Said<StyleLayer>>,
}

/// Reads a frame (`{id | name, sheet?}`), writes one (`{id | name, name? | rename?, fields?, body?, layer?}`), or makes a
/// new own frame (`{new: {from, sheet, name?, layer?}}`). A write is one transaction. A built-in frame takes a `body`
/// with a `layer`: the block of `sheet` is the one every frame without its own draws.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct TitleblockParams {
    /// The frame (an id or a name).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// With `id`: the frame's new name; without: the frame (a name or an id).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Without `id`: the frame's new name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rename: Option<String>,
    /// The sheet the block is shown for (default the project's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
    /// The fields to set: {key: value | null} (null: back to the inherited value).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fields: Option<BTreeMap<String, Option<FieldParam>>>,
    /// The block's layout (as `titleblock {id}` gives it).
    // Kept as JSON on purpose: it is read only once the frame is known to be an own one (a built-in
    // frame ignores it), so its refusal comes after the frame's, in the body's own words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<serde_json::Map<String, Value>>")]
    pub body: Option<Value>,
    /// The layer the block is written in (project or standard); needed for a built-in frame.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<ecad_electrical::commands::input::Said<StyleLayer>>,
    /// A new own frame.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new: Option<NewParams>,
}

/// A title block's body as given (`body`), checked.
///
/// # Errors
/// A body that does not read as a title block, or fails its check.
pub(crate) fn body_param(v: &Value) -> Result<TitleBlockLayout, CmdError> {
    let l: TitleBlockLayout =
        serde_json::from_value(v.clone()).map_err(|e| CmdError::input(format!("The body does not read as a title block: {e}.")))?;
    check_body(l)
}

/// `titleblocks`: every frame.
pub enum Titleblocks {}
impl Request for Titleblocks {
    const ID: &'static str = "titleblocks";
    type Params = TitleblocksParams;
    type Reply = TitleblocksReply;
}

impl Generic for Titleblocks {
    const TITLE: &'static str = "Title Blocks";
    const ACCESS: Access = Access::Reads;

    fn run(_p: TitleblocksParams, cx: &mut Cx<'_>) -> Result<Outcome<TitleblocksReply>, CmdError> {
        Ok(Outcome::answer(titleblocks_reply(cx.doc)))
    }
}

/// What `titleblock` answers: the frame read or written, or the new frame made.
///
/// The two shapes keep the keys agents have always read: untagged, `Frame` tried first.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(untagged)]
pub enum TitleblockReply {
    /// The frame read or written (`changed` after a write).
    Frame(Box<TitleBlockReply>),
    /// A new own frame.
    New {
        /// Always true.
        changed: bool,
        /// Its id.
        id: String,
        /// Its name.
        name: String,
    },
}

impl Reply for TitleblockReply {}

/// `titleblock`: a frame read, written or made.
pub enum Titleblock {}
impl Request for Titleblock {
    const ID: &'static str = "titleblock";
    type Params = TitleblockParams;
    type Reply = TitleblockReply;
}

impl Generic for Titleblock {
    const TITLE: &'static str = "Title Block";

    fn run(p: TitleblockParams, cx: &mut Cx<'_>) -> Result<Outcome<TitleblockReply>, CmdError> {
        if let Some(new) = p.new {
            return new_frame(cx, new);
        }
        // With `id`, `name` renames; without, it names the frame.
        let (frame_name, rename) = match &p.id {
            Some(_) => (None, p.name),
            None => (p.name, p.rename),
        };
        let body = p.body.filter(|b| !b.is_null());
        let writes = body.is_some() || p.fields.is_some() || rename.is_some();
        let doc = cx.doc;
        let look = cx.look;
        let id = frame(doc, p.id.as_deref(), frame_name.as_deref())?;
        let sheet_text = p.sheet;
        if !writes {
            let spec = sheet(doc, sheet_text.as_deref())?;
            return Ok(Outcome::answer(TitleblockReply::Frame(Box::new(block_reply(doc, &id, &spec, &look.frame_text(doc))?))));
        }
        let layer = p.layer.map(|l| ecad_electrical::styles::commands::styles::layer(doc, Some(l.0))).transpose()?;
        // The body is read when the frame is known to take one.
        let body = match body {
            Some(b) if layer.is_some() || (!id.is_builtin() && layer_of(doc, &id).is_some()) => Some(body_param(&b)?),
            _ => None,
        };
        let edit = FrameEdit { rename: rename.map(|n| n.trim().to_string()), fields: field_inputs(p.fields), body, layer };
        let plan = plan_edit(doc, &id, edit)?;
        let changed = !plan.ops.is_empty();
        Ok(Outcome::edit_then_try(plan.label, plan.ops, move |doc| {
            let spec = sheet(doc, sheet_text.as_deref())?;
            let mut v = block_reply(doc, &id, &spec, &look.frame_text(doc))?;
            v.style.changed = Some(changed);
            Ok(TitleblockReply::Frame(Box::new(v)))
        }))
    }
}

/// `titleblock {new: …}`: a new own frame.
fn new_frame(cx: &mut Cx<'_>, new: NewParams) -> Result<Outcome<TitleblockReply>, CmdError> {
    let doc = cx.doc;
    let spec = sheet(doc, new.sheet.as_deref())?;
    let layer = ecad_electrical::styles::commands::styles::layer(doc, new.layer.map(|l| l.0))?;
    let source = new_source(doc, new.from.as_deref())?;
    // The block as it is stored, with its columns, rows and text styles.
    let layout = match &source {
        Some(src) => sheet::frame_block(doc, src).0.clone(),
        None => TitleBlockLayout::blank(BLANK_SIZE.0, BLANK_SIZE.1),
    };
    let name = new_name(doc, new.name.as_deref(), &spec)?;
    let frame = NewFrame { name: name.clone(), spec, layer, layout, source: source.as_ref() };
    let (ops, id) = plan_new(doc, cx.ids, frame)?;
    Ok(Outcome::edit(format!("New title block {name}"), ops, TitleblockReply::New { changed: true, id: id.text(), name }))
}
