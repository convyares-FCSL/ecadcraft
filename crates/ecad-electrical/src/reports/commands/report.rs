//! `report` and `reportremove`: the project's reports ([`ecad_model::objects::report`]).
//!
//! # Semantics
//! - A report is said by its id or its name, without case. No two reports have one name.
//! - A ready-made report is changed like any other: the project then stores it, and one changed back to what is shipped, or
//!   removed, is the ready-made one again.
//! - A page's report can be the page's own ([`ReportParams::page`]): a page that shows a ready-made report, or one that another
//!   page shows too, gets a copy with the changes, so nothing else changes with it. The ready-made parts list is changed itself by the one page that shows it, while it lists the whole project.
//! - Only what is given changes. Nothing is refused because pages show the report: they show it as it is now, and a page whose
//!   report is gone says so.
//!
//! This module works no rows out: `wirelist`, the pages and `release` do ([`crate::reports::kept`]).

use std::borrow::Cow;

use ecad_model::objects::report::{
    self, BETWEEN_CABINETS, Choices, ColumnWord, FilterLine, Form, GroupLine, Lists, MAX_SORT, NoColumn, PARTS_LIST, Place, READY_MADE, Report,
    ReportColumn, ReportName, RollUp, SortLine, WIRE_LIST,
};
use ecad_model::{Document, IdAllocator, LocationId, Op, PageId, PageKind, ReportId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::CmdError;
use crate::commands::run::{Cx, Generic, Outcome, Pages, Reply, Request};
use crate::locations::designations::{self, Aspect};

/// The reports there are: the ready-made ones, then the project's own by name.
pub fn in_order(doc: &Document) -> Vec<(ReportId, Cow<'_, Report>)> {
    let mut own: Vec<_> = doc.reports().iter().filter(|(id, _)| !READY_MADE.contains(id)).map(|(id, r)| (*id, Cow::Borrowed(r))).collect();
    own.sort_by_cached_key(|(id, r)| (r.name.to_string().to_lowercase(), *id));
    READY_MADE.into_iter().filter_map(|id| Some((id, report::report(doc, id)?))).chain(own).collect()
}

fn named<'a>(doc: &'a Document, name: &str) -> Option<(ReportId, Cow<'a, Report>)> {
    in_order(doc).into_iter().find(|(_, r)| r.name.as_str().eq_ignore_ascii_case(name))
}

/// The report `said` names, by its id or its name.
///
/// # Errors
/// No such report, with the names there are.
pub fn find<'a>(doc: &'a Document, said: &str) -> Result<(ReportId, Cow<'a, Report>), CmdError> {
    let said = said.trim();
    let by_id = ReportId::parse(said).and_then(|id| Some((id, report::report(doc, id)?)));
    by_id.or_else(|| named(doc, said)).ok_or_else(|| {
        let names: Vec<String> = in_order(doc).iter().map(|(_, r)| r.name.to_string()).collect();
        CmdError::refused(format!("There is no report {said:?}; there are {}.", names.join(", ")))
    })
}

/// `name`, or with the first number that makes it no other report's.
fn free_name(doc: &Document, name: &str) -> Result<ReportName, CmdError> {
    let numbered = (2u32..).map(|n| format!("{name} {n}"));
    let free = std::iter::once(name.to_string()).chain(numbered).find(|n| named(doc, n).is_none()).unwrap_or_default();
    ReportName::new(&free).map_err(|e| CmdError::input(e.to_string()))
}

/// The place a report is of, said to `report`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PlaceParam {
    /// The whole project.
    Project,
    /// This location and all in it: the wires with both ends in it, the cables with one, the connectors with either
    /// half, the terminals of its strips, the channels of its PLC nodes. A tag (`+CP1`) or a location's key.
    Location(String),
    /// The wires that run from one cabinet to another in no cable: a wire list alone.
    BetweenCabinets,
}

/// Makes a report, or changes one: its columns, which rows it lists, their order, their headings and the place it is of. The
/// pages that show it and a release's files change with it; the lists on screen do not. Only what is given changes. One
/// transaction.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReportParams {
    /// The report to change, by its id or name (default: a new report). `Parts list`, `Purchase list`, `Wire list`,
    /// `Wires between cabinets`, `Cable schedule`, `Cable types`, `Connector plan`, `Wire types`, `Fuses`, `Device list`,
    /// `Terminal list` and `I/O list` are there in every project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<String>,
    /// The page whose report to change, in place of `report`. A page that shows a ready-made report, or one another page shows
    /// too, gets a report of its own with the changes: the other stays as it is. The one page of the ready-made `Parts list`
    /// changes that report itself, unless a place or a filter leaves parts out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
    /// For a new report: the report it starts as (default `Wire list`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy: Option<String>,
    /// Its name, at most 40 characters (default for a new one: that of the report it starts as, with its location or a number).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Its columns, the whole list in order, each once: `{"field": "wire_number"}`, with a `heading` to call it something else.
    /// Each list has columns of its own; one it has not is refused with those it has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub columns: Option<Vec<ReportColumn<ColumnWord>>>,
    /// Which rows it lists: lines that must all hold, the whole list (`[]`: every row), such as
    /// `{"field": "cross_section", "test": {"is": "0.75"}}`. The tests are `is`, `is_not`, `contains`, `is_blank` and
    /// `is_not_blank`. A field need not be one of its columns; without a `field`, any column will do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<Vec<FilterLine<ColumnWord>>>,
    /// What its rows are sorted by, the first first, at most three, the whole list: `{"field": "from", "descending": true}`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<Vec<SortLine<ColumnWord>>>,
    /// Put its rows under headings, one for each value of a field: `{"field": "from_device"}`, with `"new_sheet": true` for
    /// each heading on a sheet of its own. A parts list by `location`, `function`, `device_type` or `supplier` has a row for a
    /// part under each one it is used with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<GroupLine<ColumnWord>>,
    /// Take its headings off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_group: bool,
    /// The place it is of: `"project"`, `{"location": "+CP1"}` or `"between_cabinets"`.
    #[serde(default, rename = "where", skip_serializing_if = "Option::is_none")]
    pub place: Option<PlaceParam>,
    /// The level its locations are rolled up to: `all`, or `1` to `8`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roll_up: Option<RollUp>,
    /// How its page draws it: `list`, or `ruled` with its columns boxed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<Form>,
    /// Whether rows that say the same in every column shown are one line, with quantities and lengths added up and how many it
    /// stands for in its quantity column, or in a `qty` put last. An agent's row then has the ids of the first of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub join: Option<bool>,
    /// Whether a release writes it (default for a new one: no).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<bool>,
}

/// What `report` answers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ReportChanged {
    /// The report.
    pub report: ReportId,
    /// Its name now.
    pub name: String,
    /// Whether anything changed.
    pub changed: bool,
    /// What was done, in words.
    pub message: String,
}

impl Reply for ReportChanged {}

/// `report`: makes or changes a report.
pub enum ReportCmd {}
impl Request for ReportCmd {
    const ID: &'static str = "report";
    type Params = ReportParams;
    type Reply = ReportChanged;
}

/// The choices `c` with what is given.
fn choices(p: &ReportParams, c: Choices<ColumnWord>) -> Result<Choices<ColumnWord>, CmdError> {
    if let Some(columns) = &p.columns {
        if columns.is_empty() {
            return Err(CmdError::input("A report has at least one column."));
        }
        let mut seen: Vec<&ColumnWord> = Vec::new();
        for c in columns {
            if seen.contains(&&c.field) {
                return Err(CmdError::input(format!("Column `{}` is there twice.", c.field.as_str())));
            }
            seen.push(&c.field);
        }
    }
    if p.sort.as_ref().is_some_and(|s| s.len() > MAX_SORT) {
        return Err(CmdError::input(format!("A report is sorted by at most {MAX_SORT} columns.")));
    }
    if p.group.is_some() && p.no_group {
        return Err(CmdError::input("Give `group` or `no_group`, not both."));
    }
    Ok(Choices {
        columns: p.columns.clone().unwrap_or(c.columns),
        filter: p.filter.clone().unwrap_or(c.filter),
        sort: p.sort.clone().unwrap_or(c.sort),
        group: if p.no_group { None } else { p.group.clone().or(c.group) },
    })
}

impl ReportParams {
    /// The report `was` with what is given here.
    fn apply(&self, doc: &Document, own: Option<ReportId>, was: Report) -> Result<Report, CmdError> {
        let name = match self.name.as_deref().map(str::trim) {
            None => was.name,
            Some(n) => {
                let name = ReportName::new(n).map_err(|e| CmdError::input(format!("A report's name: {e}")))?;
                if in_order(doc).iter().any(|(id, r)| Some(*id) != own && r.name.as_str().eq_ignore_ascii_case(n)) {
                    return Err(CmdError::refused(format!("Another report is called {name}.")));
                }
                name
            }
        };
        let place = match &self.place {
            None => was.place,
            Some(PlaceParam::Project) => Place::Project,
            Some(PlaceParam::BetweenCabinets) => Place::BetweenCabinets,
            Some(PlaceParam::Location(said)) => {
                let entry = designations::lookup(doc, Aspect::Location, said)?;
                let id = entry.and_then(|e| designations::raw(&e.key)).map(LocationId);
                Place::Location(id.ok_or_else(|| CmdError::refused(format!("There is no location {said}.")))?)
            }
        };
        if place == Place::BetweenCabinets && !matches!(was.lists, Lists::Wires(_)) {
            return Err(CmdError::refused("Only a list of wires can be of those between two cabinets."));
        }
        let lists = was.lists.with(&choices(self, was.lists.words())?).map_err(|NoColumn { word, columns }| {
            CmdError::input(format!("That list has no column `{}`; it has {}.", word.as_str(), columns.join(", ")))
        })?;
        // A copy is not written because the report it starts as is.
        let release = if own.is_some() { was.release } else { None };
        let (roll_up, form) = (self.roll_up.unwrap_or(was.roll_up), self.form.unwrap_or(was.form));
        let mut after = Report { name, lists, place, roll_up, form, release, join: self.join.unwrap_or(was.join) };
        match (self.release, own) {
            (Some(on), Some(id)) => after.set_released(id, on),
            (Some(on), None) => after.release = on.then_some(true),
            (None, _) => {}
        }
        Ok(after)
    }
}

/// The ops that make report `id` be `after`.
fn write(doc: &Document, id: ReportId, after: Report) -> Vec<Op> {
    let shipped = report::as_shipped(doc, id);
    match doc.reports().get(&id) {
        Some(before) if *before == after => Vec::new(),
        Some(before) if shipped.as_ref() == Some(&after) => vec![Op::DeleteReport { id, report: before.clone() }],
        Some(before) => vec![Op::ModifyReport { id, before: before.clone(), after }],
        None if shipped.as_ref() == Some(&after) => Vec::new(),
        None => vec![Op::CreateReport { id, report: after }],
    }
}

/// A new report as `p` says, its id and its record: what `report` makes, and `newpage` with a page that shows it. Last, its
/// name before a number made it no other report's: a page of it is titled by that.
///
/// # Errors
/// A report or page to change is named; the choices' refusals.
pub fn plan_new(doc: &Document, ids: &mut IdAllocator, p: &ReportParams) -> Result<(ReportId, Report, String), CmdError> {
    if p.report.is_some() || p.page.is_some() {
        return Err(CmdError::input("A new report is given by its choices; leave `report` and `page` out."));
    }
    let start = match &p.copy {
        Some(said) => find(doc, said)?.1.into_owned(),
        None => {
            let like = if p.place == Some(PlaceParam::BetweenCabinets) { BETWEEN_CABINETS } else { WIRE_LIST };
            report::report(doc, like).ok_or_else(|| CmdError::refused("There is no wire list to start from."))?.into_owned()
        }
    };
    let base = ecad_model::naming::text::clip(start.name.as_str(), 24).to_string();
    let mut made = p.apply(doc, None, start)?;
    let mut wanted = made.name.to_string();
    if p.name.is_none() {
        let at = match made.place {
            Place::Location(l) => designations::designation_of(doc, Aspect::Location, &l.hex()),
            Place::Project | Place::BetweenCabinets => None,
        };
        let named = at.map(|tag| format!("{base} {tag}")).filter(|n| ReportName::new(n).is_ok()).unwrap_or(base);
        made.name = free_name(doc, &named)?;
        wanted = named;
    }
    Ok((ids.fresh(), made, wanted))
}

/// The ops that change the report page `page` shows as `p` says, and the report it shows then: its own, or a copy when it is a
/// ready-made one or another page shows it too.
fn change_of_page(doc: &Document, ids: &mut IdAllocator, page: PageId, p: &ReportParams) -> Result<(ReportId, String, Vec<Op>), CmdError> {
    let before = doc.pages().get(&page).ok_or(CmdError::NotFound(ecad_model::Noun::Page))?;
    let id = before.kind.report().ok_or_else(|| CmdError::refused("That page shows no report whose choices can be changed."))?;
    let kept = report::report(doc, id).map(Cow::into_owned);
    let others = || doc.pages().iter().any(|(other, x)| *other != page && x.kind.report() == Some(id));
    // The ready-made parts list numbers the parts of the whole project, on panels too: its page changes it, so the two agree. A
    // page of some of the parts gets its own, and the project's list stays whole.
    let own_to_change =
        |r: &Report| !READY_MADE.contains(&id) || (id == PARTS_LIST && r.place == Place::Project && r.lists.words().filter.is_empty());
    if let Some(was) = kept.clone().filter(|_| !others()) {
        let after = p.apply(doc, Some(id), was)?;
        if own_to_change(&after) {
            return Ok((id, after.name.to_string(), write(doc, id, after)));
        }
    }
    let start = kept.clone().or_else(|| report::ready_made(WIRE_LIST)).ok_or_else(|| CmdError::refused("There is no wire list to start from."))?;
    let mut after = p.apply(doc, None, start)?;
    if kept.as_ref().is_some_and(|k| *k == Report { release: k.release, ..after.clone() }) && p.release.is_none() {
        return Ok((id, after.name.to_string(), Vec::new()));
    }
    if p.name.is_none() {
        after.name = free_name(doc, &ecad_model::naming::text::clip(after.name.as_str(), 36))?;
    }
    let own: ReportId = ids.fresh();
    let mut now = before.clone();
    now.kind = PageKind::Report { report: own };
    let name = after.name.to_string();
    let ops = vec![Op::CreateReport { id: own, report: after }, Op::ModifyPage { id: page, before: before.clone(), after: now }];
    Ok((own, name, ops))
}

impl Generic for ReportCmd {
    const TITLE: &'static str = "Report";
    const PAGES: Pages = Pages::Any;

    fn run(p: ReportParams, cx: &mut Cx<'_>) -> Result<Outcome<ReportChanged>, CmdError> {
        let doc = cx.doc;
        if let Some(page) = p.page {
            if p.report.is_some() || p.copy.is_some() {
                return Err(CmdError::input("Give `page`, or `report` or `copy`: a page's report is the one it shows."));
            }
            let (id, name, ops) = change_of_page(doc, cx.ids, page, &p)?;
            let changed = !ops.is_empty();
            let number = ecad_model::document::book::Book::of(doc).number(doc, page);
            let message = if changed { format!("Updated page {number}.") } else { format!("Page {number} is so already.") };
            return Ok(Outcome::edit_if_any("Update page", ops, ReportChanged { report: id, name, changed, message }).echo_message());
        }
        let Some(said) = &p.report else {
            let (id, report, _) = plan_new(doc, cx.ids, &p)?;
            let name = report.name.to_string();
            let reply = ReportChanged { report: id, message: format!("Made report {name}."), name, changed: true };
            return Ok(Outcome::edit("New report", vec![Op::CreateReport { id, report }], reply).echo_message());
        };
        if p.copy.is_some() {
            return Err(CmdError::refused("`copy` is for a new report: leave `report` out."));
        }
        let (id, was) = find(doc, said)?;
        let after = p.apply(doc, Some(id), was.into_owned())?;
        let name = after.name.to_string();
        let ops = write(doc, id, after);
        let changed = !ops.is_empty();
        let message = if changed { format!("Changed report {name}.") } else { format!("Report {name} is so already.") };
        Ok(Outcome::edit_if_any("Report", ops, ReportChanged { report: id, name, changed, message }).echo_message())
    }
}

/// Removes a report. A ready-made one is as shipped again. The pages that showed it stay, and say that it is gone. One
/// transaction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReportremoveParams {
    /// The report, by its id or name.
    pub report: String,
}

/// `reportremove`: removes a report.
pub enum Reportremove {}
impl Request for Reportremove {
    const ID: &'static str = "reportremove";
    type Params = ReportremoveParams;
    type Reply = ReportChanged;
}

impl Generic for Reportremove {
    const TITLE: &'static str = "Remove Report";
    const PAGES: Pages = Pages::Any;

    fn run(p: ReportremoveParams, cx: &mut Cx<'_>) -> Result<Outcome<ReportChanged>, CmdError> {
        let doc = cx.doc;
        let (id, was) = find(doc, &p.report)?;
        let name = was.name.to_string();
        let shipped = READY_MADE.contains(&id);
        let ops: Vec<Op> = doc.reports().get(&id).map(|r| Op::DeleteReport { id, report: r.clone() }).into_iter().collect();
        let message = match (shipped, ops.is_empty()) {
            (true, true) => format!("Report {name} is as shipped already."),
            (true, false) => format!("Report {name} is as shipped again."),
            (false, _) => format!("Removed report {name}."),
        };
        let changed = !ops.is_empty();
        Ok(Outcome::edit_if_any("Remove report", ops, ReportChanged { report: id, name, changed, message }).echo_message())
    }
}
