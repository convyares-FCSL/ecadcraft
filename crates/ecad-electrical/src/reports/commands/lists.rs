//! The report lists: `bom`, `wirelist`, `wiretypes` and `cablelist`
//! read the kept report models and answer a page of rows, or write it as CSV or Excel. Their parameters, the
//! paging, each row's ids and the replies sit here; each column's key is its column type's
//! ([`crate::reports::kept::WireColumn`], [`crate::reports::kept::CableColumn`], [`crate::reports::kept::BomColumn`]); the commands are generic
//! ([`crate::commands::run`]). Excludes the Print Book, which is the engine's.

use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::commands::request::{Reply, Request};
use crate::commands::run::{Access, Cx, Generic, Io, Outcome, Pages};
use crate::error::CmdError;
use crate::language::{Language, Prints};
use crate::reports::kept::{BomColumn, BomField, Listed, ReportModels, RowsOf};
use crate::reports::{self, Group, ReportColumn, Row, Table};
use ecad_model::objects::report::WireTypeColumn;
use ecad_model::{CableId, DeviceId, Document, LoosePartId, WireId, Word};

/// The optional columns of a `bom` call.
#[derive(Default)]
pub(crate) struct BomColumns {
    article: bool,
    datasheet: bool,
    link: bool,
    part_type: bool,
    /// The rating columns (`rating.<word>`), in order.
    ratings: Vec<&'static str>,
    /// The user fields (`user.<name>`), one for each name.
    user: Vec<ecad_model::objects::fields::FieldId>,
}

/// `bom`'s `columns` for this call (`None`: as the project's report settings say).
///
/// # Errors
/// A column that is not optional; a user field no type of object has.
pub(crate) fn bom_columns(doc: &ecad_model::Document, columns: Option<&[String]>) -> Result<Option<BomColumns>, CmdError> {
    let Some(cols) = columns else { return Ok(None) };
    let mut out = BomColumns::default();
    for c in cols {
        if let Some(name) = c.strip_prefix(crate::user_fields::PREFIX) {
            let f = crate::user_fields::of_name(doc, name)?;
            if !out.user.contains(&f) {
                out.user.push(f);
            }
            continue;
        }
        let word = c
            .strip_prefix(ecad_model::objects::devices::RATING_OF_PREFIX)
            .and_then(|w| reports::bom::rating_column_words(w))
            .and_then(|w| w.first().copied());
        match (c.as_str(), word) {
            ("supplier_part_no", _) => out.article = true,
            ("datasheet", _) => out.datasheet = true,
            ("link", _) => out.link = true,
            ("part_type", _) => out.part_type = true,
            (_, Some(w)) if !out.ratings.contains(&w) => out.ratings.push(w),
            _ => {
                return Err(CmdError::refused(
                    "`columns` lists optional columns: \"supplier_part_no\", \"datasheet\", \"link\", \"part_type\", \"rating.<word>\" (a rating field word) and \"user.<name>\" (a user field's), each once",
                ));
            }
        }
    }
    Ok(Some(out))
}

/// `limit`, `after`, `excel_safe` and `path` of a report command, read.
pub(crate) struct Paging {
    pub limit: usize,
    pub after: usize,
    pub excel_safe: bool,
    pub path: Option<String>,
}

impl Paging {
    /// The paging a report call asks for: `limit` clamped to 1..=[`reports::MAX_LIMIT`]
    /// (default [`reports::DEFAULT_LIMIT`]), `after` 0 and `excel_safe` true by default.
    pub(crate) fn of(limit: Option<u64>, after: Option<u64>, excel_safe: Option<bool>, path: Option<String>) -> Paging {
        Paging {
            limit: limit.map_or(reports::DEFAULT_LIMIT, |n| usize::try_from(n).unwrap_or(usize::MAX)).clamp(1, reports::MAX_LIMIT),
            after: after.map_or(0, |n| usize::try_from(n).unwrap_or(usize::MAX)),
            excel_safe: excel_safe.unwrap_or(true),
            path,
        }
    }
}

/// What a `bom` row counts: a device's part line, an item, or what a panel layout draws.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(untagged)]
pub enum BomEntry {
    /// A device's main part (line 0) or one of its part lines.
    Device {
        /// The device.
        device: DeviceId,
        /// The part line (0: its main part).
        line: u8,
        /// Its kit's sub-parts, when it has any (or misses some).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sub: Option<Vec<String>>,
    },
    /// An item: a loose part, named by its own id.
    Item {
        /// The item.
        item: LoosePartId,
        /// Its kit's sub-parts, when it has any (or misses some).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sub: Option<Vec<String>>,
    },
    /// An enclosure, by its own part.
    Enclosure {
        /// The enclosure.
        enclosure: ecad_model::EnclosureId,
    },
    /// The gland at one end of a cable.
    Gland {
        /// The cable.
        cable: CableId,
        /// Its end: `from` or `to`.
        end: String,
    },
    /// The ferrules on the wires of a wire type.
    Ferrules {
        /// The wire type.
        wire_type: String,
    },
    /// A drawn rail or trunking run, in metres of its cut length.
    Run {
        /// The rail or trunking run.
        panel_item: ecad_model::PanelItemId,
    },
}

/// The ids of a `bom` row: its devices, an accessory's item and strip, and what the row counts.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct BomRowIds {
    /// Which row it is, for `bomorder`; absent for a line nested under its device, and for a part nothing is said of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<ecad_model::objects::bom::BomRowId>,
    /// The devices it lists.
    pub devices: Vec<DeviceId>,
    /// An accessory row: the accessory it counts (`end_stop`, `jumper_bar`…).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accessory: Option<String>,
    /// An accessory row: its strip, when the row is one strip's (else `devices`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strip: Option<DeviceId>,
    /// What it counts.
    pub entries: Vec<BomEntry>,
    /// Nested lines: the kit it lists under.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kit: Option<String>,
}

/// The ids of each `bom` row (`group`, kits `nested`).
pub(crate) fn bom_ids(o: &ReportModels, group: Group, nested: bool) -> Vec<BomRowIds> {
    o.bom_with(group, nested)
        .iter()
        .map(|r| {
            // An accessory row names its item, and its strip when it is one strip's.
            let (accessory, strip) = match (&r.accessory, r.devices.as_slice()) {
                (Some(a), [c]) => (Some(a.to_string()), Some(*c)),
                (Some(a), _) => (Some(a.to_string()), None),
                _ => (None, None),
            };
            let entries = r
                .entries
                .iter()
                .filter_map(|(c, n)| o.entry(*c, *n))
                .map(|e| {
                    let sub = (!e.subs.is_empty() || !e.missing.is_empty()).then(|| e.subs.clone());
                    match e.owner {
                        reports::Owner::Device(component) => BomEntry::Device { device: component, line: e.line, sub },
                        reports::Owner::Loose(item) => BomEntry::Item { item, sub },
                        reports::Owner::Enclosure(enclosure) => BomEntry::Enclosure { enclosure },
                        reports::Owner::PanelItem(panel_item) => BomEntry::Run { panel_item },
                        reports::Owner::Gland(cable, side) => BomEntry::Gland { cable, end: side.word().to_string() },
                        reports::Owner::Ferrules(w) => BomEntry::Ferrules {
                            wire_type: o.wire(w).and_then(|r| r.wire_type.as_ref()).map_or_else(String::new, |(id, _)| id.text()),
                        },
                    }
                })
                .collect();
            BomRowIds { row: r.id.clone(), devices: r.devices.clone(), accessory, strip, entries, kit: if nested { r.kit.clone() } else { None } }
        })
        .collect()
}

/// The ids of a `wirelist` row.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct WireRowIds {
    /// The wire.
    pub wire: WireId,
    /// Its user fields that have a name or a value.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub user_fields: Vec<crate::user_fields::UserField>,
}

/// The ids of the row of wire `wire`.
fn wire_id(doc: &ecad_model::Document, wire: WireId) -> WireRowIds {
    let values = doc.wires().get(&wire).map(|w| &w.user);
    let user_fields = values.map(|v| crate::user_fields::rows(doc, ecad_model::objects::fields::Object::Wire, v)).unwrap_or_default();
    WireRowIds { wire, user_fields }
}

/// The ids of each `wirelist` row.
pub(crate) fn wire_ids(doc: &ecad_model::Document, o: &ReportModels) -> Vec<WireRowIds> {
    o.wires().iter().map(|r| wire_id(doc, r.conductor)).collect()
}

/// The ids of a `cablelist` row, beside its cells (`used_text`, `spare_text`).
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct CableRowIds {
    /// The cable.
    pub cable: CableId,
    /// How many of its cores are used.
    pub used: usize,
    /// How many members are over its core offer.
    pub over: usize,
    /// The spare cores (absent when its offer is unknown).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spare: Option<Vec<String>>,
    /// The devices and strips at its From end.
    pub from_devices: Vec<String>,
    /// The devices and strips at its To end.
    pub to_devices: Vec<String>,
    /// Its slashes in book order, each with the cores it shows.
    pub slashes: Vec<crate::cables::slash::SlashCores>,
    /// Its user fields that have a name or a value.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub user_fields: Vec<crate::user_fields::UserField>,
}

/// The ids of each `cablelist` row (the cables not drawn too when `include`).
pub(crate) fn cable_ids(doc: &ecad_model::Document, o: &ReportModels, include: bool) -> Vec<CableRowIds> {
    o.cables()
        .iter()
        .filter(|r| include || r.drawn)
        .map(|r| CableRowIds {
            cable: r.cable,
            used: r.count.used(),
            over: r.count.over.len(),
            // Only when the offer is known (absent keys are left out, not null).
            spare: r.count.offer.is_some().then(|| r.count.spare.clone()),
            from_devices: r.from_devices.clone(),
            to_devices: r.to_devices.clone(),
            slashes: crate::cables::slash::slashes(doc, r.cable),
            user_fields: doc
                .cables()
                .get(&r.cable)
                .map(|c| crate::user_fields::rows(doc, ecad_model::objects::fields::Object::Cable, &c.user))
                .unwrap_or_default(),
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// The commands

/// A report's answer: a page of its rows, or with `path` the file written.
///
/// The two shapes keep the keys agents have always read (`rows` is the rows, or how many were written), so
/// they are told apart by `path`, not by a tag: untagged.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(untagged)]
pub enum ReportReply<I> {
    /// With `path`: the file written.
    Written {
        /// The file written.
        path: String,
        /// How many rows it holds.
        rows: usize,
        /// How many cells are flagged `?`.
        flagged: usize,
        /// What was done, in words.
        message: String,
    },
    /// A page of rows.
    Page {
        /// The rows of this page.
        rows: Vec<Row<I>>,
        /// How many rows the report has.
        total: usize,
        /// How many cells are flagged `?`.
        flagged: usize,
        /// The `after` of the next page (absent: this is the last).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        next: Option<usize>,
    },
}

impl<I: Serialize + DeserializeOwned + JsonSchema + 'static> Reply for ReportReply<I> {}

/// A report's result: the page of rows asked for, each cell under its column's key, or with `path` the file
/// written, in the project's drawing language.
///
/// # Errors
/// `t` is not a table of `columns`, or `ids` not one per row ([`reports::rows`]).
fn report_result<C: ReportColumn, I: 'static>(
    doc: &Document, t: Table, columns: &[C], ids: Vec<I>, pg: Paging, what: &str, sheet: &str,
) -> Result<Outcome<ReportReply<I>>, CmdError> {
    let flagged = t.flagged();
    if let Some(path) = pg.path {
        let marked = if flagged == 1 { "1 cell marked ?".to_string() } else { format!("{flagged} cells marked ?") };
        let rows = t.rows.len();
        let message = format!("Wrote {rows} {what} rows to {path} ({marked}).");
        let t = Language::of(doc).table(t);
        let bytes =
            if reports::is_excel(&path) { crate::lists::xlsx::write(&[t.sheet(sheet)])? } else { reports::csv(&t, pg.excel_safe).into_bytes() };
        let mut out = Outcome::answer(ReportReply::Written { path, rows, flagged, message });
        out.writes.push(("path", bytes));
        return Ok(out);
    }
    let all = reports::rows(&t, columns, ids)?;
    let total = all.len();
    let rows = all.into_iter().skip(pg.after).take(pg.limit).collect();
    let next = (pg.after.saturating_add(pg.limit) < total).then(|| pg.after + pg.limit);
    Ok(Outcome::answer(ReportReply::Page { rows, total, flagged, next }))
}

/// Of `ids`, one for each row `l` lists, those of the first row of each line.
fn first_of_each<I>(l: &Listed, ids: Vec<I>) -> Vec<I> {
    let first: std::collections::HashSet<usize> = (0..l.table.rows.len()).map(|line| l.rows_of(line).start).collect();
    ids.into_iter().enumerate().filter(|(i, _)| first.contains(i)).map(|(_, id)| id).collect()
}

/// The file a report writes.
const FILE: Io = Io { reads: &[], writes: &["path"] };

/// How `bom` lists a kit's lines.
#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Lines {
    /// One row per part.
    Flat,
    /// A kit's parts under its row.
    Nested,
}

/// The bill of materials, a page at a time, or written to a CSV or Excel file. `columns` and `lines` override the
/// project's report settings for this call only. Changes nothing in the project.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct BomParams {
    /// Location (default) or part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<Group>,
    /// Optional columns for this call: "supplier_part_no", "datasheet" and "link" (its web addresses), "part_type" (what each part is on its device), `rating.<word>` (a rating field word:
    /// "rating.current") and `user.<name>` (a user field, by the name Settings gives it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub columns: Option<Vec<String>>,
    /// "flat" or "nested" for this call.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<Lines>,
    /// Write the list to this file instead: CSV, or an Excel workbook when its name ends in `.xlsx`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Guard cells a spreadsheet would read as a formula (default true).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub excel_safe: Option<bool>,
    /// At most this many rows (default 500, at most 5000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    /// Skip this many rows (the `next` a previous call gave).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<u64>,
}

/// `bom`: the bill of materials.
pub enum Bom {}
impl Request for Bom {
    const ID: &'static str = "bom";
    type Params = BomParams;
    type Reply = ReportReply<BomRowIds>;
}

impl Generic for Bom {
    const TITLE: &'static str = "Bill of Materials";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;
    const IO: Io = FILE;

    fn run(p: BomParams, cx: &mut Cx<'_>) -> Result<Outcome<ReportReply<BomRowIds>>, CmdError> {
        let group = p.group.unwrap_or_default();
        // The report settings for this call only.
        let columns = bom_columns(cx.doc, p.columns.as_deref())?;
        let lines = p.lines.map(|l| l == Lines::Nested);
        let to_file = p.path.is_some();
        let pg = Paging::of(p.limit, p.after, p.excel_safe, p.path);
        let o = cx.derived.reports(cx.doc);
        let BomColumns { article, datasheet, link, part_type, ratings, user } = columns.unwrap_or_else(|| BomColumns {
            article: o.view.article,
            datasheet: o.view.datasheet,
            link: o.view.link,
            part_type: o.view.part_type,
            ratings: o.view.ratings.clone(),
            user: o.view.user.clone(),
        });
        let view =
            reports::BomView { article, datasheet, link, part_type, ratings, user, nested: lines.unwrap_or(o.view.nested), setup: o.view.setup };
        let nested = view.nested && group == Group::Location;
        let columns = BomColumn::columns(group, &view, true);
        let mut t = o.bom_table_numbered(cx.doc, group, view, true);
        // An answer's `unit` is the word `bomitem` and `partline` take; the file has the word people read.
        if !to_file && let Some(unit) = columns.iter().position(|c| *c == BomColumn::Field(BomField::Unit)) {
            for cell in t.rows.iter_mut().filter_map(|r| r.get_mut(unit)).filter(|c| c.text == reports::EACH) {
                cell.text = Word::word(ecad_model::objects::loose_part::ItemUnit::Each).to_string();
            }
        }
        let ids = bom_ids(o, group, nested);
        report_result(cx.doc, t, &columns, ids, pg, "BOM", "BOM")
    }
}

/// Every wire by its number with every column there is, or one report's rows and columns in its order, a page at a time, or
/// written to a CSV or Excel file. Changes nothing in the project.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct WirelistParams {
    /// List this report, by its id or name, as its page and a release list it (default: every wire).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<String>,
    /// Write the list to this file instead: CSV, or an Excel workbook when its name ends in `.xlsx`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Guard cells a spreadsheet would read as a formula (default true).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub excel_safe: Option<bool>,
    /// At most this many rows (default 500, at most 5000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    /// Skip this many rows (the `next` a previous call gave).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<u64>,
}

/// `wirelist`: the wire report.
pub enum Wirelist {}
impl Request for Wirelist {
    const ID: &'static str = "wirelist";
    type Params = WirelistParams;
    type Reply = ReportReply<WireRowIds>;
}

impl Generic for Wirelist {
    const TITLE: &'static str = "Wire Report";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;
    const IO: Io = FILE;

    fn run(p: WirelistParams, cx: &mut Cx<'_>) -> Result<Outcome<ReportReply<WireRowIds>>, CmdError> {
        let pg = Paging::of(p.limit, p.after, p.excel_safe, p.path);
        let o = cx.derived.reports(cx.doc);
        if let Some(said) = &p.report {
            let (id, r) = super::report::find(cx.doc, said)?;
            let l = o.listed(cx.doc, id).ok_or(CmdError::refused("The report is no longer in the project."))?;
            let RowsOf::Wires(columns, wires) = &l.of else {
                return Err(CmdError::input(format!("Report {} is no wire list.", r.name)));
            };
            let ids = wires.iter().map(|w| wire_id(cx.doc, *w)).collect();
            return report_result(cx.doc, l.table.clone(), &l.columns(columns), first_of_each(&l, ids), pg, "wire", r.name.as_str());
        }
        let t = o.wire_table();
        report_result(cx.doc, t, &o.wire_columns(), wire_ids(cx.doc, o), pg, "wire", "Wires")
    }
}

/// The wire types, or one report's rows and columns in its order, a page at a time, or written to a CSV or Excel file. Changes nothing in the project.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct WiretypesParams {
    /// List this report, by its id or name, as its page and a release list it (default: every wire type).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<String>,
    /// Write the list to this file instead: CSV, or an Excel workbook when its name ends in `.xlsx`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Guard cells a spreadsheet would read as a formula (default true).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub excel_safe: Option<bool>,
    /// At most this many rows (default 500, at most 5000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    /// Skip this many rows (the `next` a previous call gave).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<u64>,
}

/// The ids of a `wiretypes` row.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct WireTypeRowIds {
    /// The wires of this type, size and colour (its cell `wires` is their number).
    pub wire_ids: Vec<WireId>,
}

/// `wiretypes`: the wire to buy, by its type.
pub enum Wiretypes {}
impl Request for Wiretypes {
    const ID: &'static str = "wiretypes";
    type Params = WiretypesParams;
    type Reply = ReportReply<WireTypeRowIds>;
}

impl Generic for Wiretypes {
    const TITLE: &'static str = "Wire Types";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;
    const IO: Io = FILE;

    fn run(p: WiretypesParams, cx: &mut Cx<'_>) -> Result<Outcome<ReportReply<WireTypeRowIds>>, CmdError> {
        let pg = Paging::of(p.limit, p.after, p.excel_safe, p.path);
        let o = cx.derived.reports(cx.doc);
        if let Some(said) = &p.report {
            let (id, r) = super::report::find(cx.doc, said)?;
            let l = o.listed(cx.doc, id).ok_or(CmdError::refused("The report is no longer in the project."))?;
            let RowsOf::WireTypes(columns, wires) = &l.of else {
                return Err(CmdError::input(format!("Report {} is no wire type list.", r.name)));
            };
            let of_line = |line| wires.get(l.rows_of(line)).unwrap_or_default().concat();
            let ids = (0..l.table.rows.len()).map(|line| WireTypeRowIds { wire_ids: of_line(line) }).collect();
            return report_result(cx.doc, l.table.clone(), &l.columns(columns), ids, pg, "wire type", r.name.as_str());
        }
        let rows = reports::wire_types::rows(cx.doc, o.wires());
        let t = o.wire_type_table(&rows);
        let ids = rows.into_iter().map(|r| WireTypeRowIds { wire_ids: r.wires }).collect();
        report_result(cx.doc, t, WireTypeColumn::ALL, ids, pg, "wire type", "Wire types")
    }
}

/// The cable report, a page at a time, or written to a CSV or Excel file. Changes nothing in the project.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct CablelistParams {
    /// Write the list to this file instead: CSV, or an Excel workbook when its name ends in `.xlsx`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Guard cells a spreadsheet would read as a formula (default true).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub excel_safe: Option<bool>,
    /// At most this many rows (default 500, at most 5000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    /// Skip this many rows (the `next` a previous call gave).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<u64>,
    /// List this report, by its id or name, as its page and a release list it (default: every cable, as Wiring ▸ Cables has
    /// them).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<String>,
    /// Also the cables not drawn (default true). A report has its own rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_not_drawn: Option<bool>,
}

/// `cablelist`: the cable report.
pub enum Cablelist {}
impl Request for Cablelist {
    const ID: &'static str = "cablelist";
    type Params = CablelistParams;
    type Reply = ReportReply<CableRowIds>;
}

impl Generic for Cablelist {
    const TITLE: &'static str = "Cable Report";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;
    const IO: Io = FILE;

    fn run(p: CablelistParams, cx: &mut Cx<'_>) -> Result<Outcome<ReportReply<CableRowIds>>, CmdError> {
        let pg = Paging::of(p.limit, p.after, p.excel_safe, p.path);
        // The cables not drawn are listed unless this run says not.
        let include = p.include_not_drawn.unwrap_or(true);
        let o = cx.derived.reports(cx.doc);
        if let Some(said) = &p.report {
            let (id, r) = super::report::find(cx.doc, said)?;
            let l = o.listed(cx.doc, id).ok_or(CmdError::refused("The report is no longer in the project."))?;
            let RowsOf::Cables(columns, cables) = &l.of else {
                return Err(CmdError::input(format!("Report {} is no cable list.", r.name)));
            };
            let mut ids: std::collections::BTreeMap<CableId, CableRowIds> = cable_ids(cx.doc, o, true).into_iter().map(|r| (r.cable, r)).collect();
            let ids = cables.iter().filter_map(|k| ids.remove(k)).collect();
            return report_result(cx.doc, l.table.clone(), &l.columns(columns), first_of_each(&l, ids), pg, "cable", r.name.as_str());
        }
        let t = o.cable_table_with(include);
        let ids = cable_ids(cx.doc, o, include);
        report_result(cx.doc, t, &o.cable_columns(include), ids, pg, "cable", "Cables")
    }
}
