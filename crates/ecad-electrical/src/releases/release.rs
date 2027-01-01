//! The pre-release check plan: the
//! check's groups ([`Group`]) and counts, `checks.csv`, the file stem and folder names, and the
//! words of the refusals and stops a release gives, and the generated lists of the folder
//! ([`LISTS`]).
//!
//! # Semantics
//! - A check row shows in one [`Group`]: every error-severity row in **Errors**, the others by
//!   their kind ([`group_of`]), and a kind no group is for in **Other** (a view: kinds keep their
//!   severities).
//! - [`nothing_changed`] warns, never refuses, when every step since the last issue only edited
//!   revision fields.
//!
//! This module intentionally contains **no** file writing, project reading or clock: the engine
//! builds and writes the release folder and records the issue.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::document::project::ChecksLeftOut;
use ecad_model::naming::numbering::Places;
use ecad_model::objects::report;
use ecad_model::{Document, GenKind, Op, PageId, ReportId, Transaction};

use crate::checks::{Check, Kind, Listed, Sentence, Severity};
use crate::pages::laid_out::ReportPages;
use crate::reports::kept::ReportModels;
use crate::reports::{Cell, Table};

ecad_model::word_enum! {
    /// What a release accepts: the check's errors.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Accept {
        Errors,
    }
}

ecad_model::word_enum! {
    /// What an issue does with provisional tags and wire numbers.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Provisional {
        /// Number them first, in one transaction before the issue.
        Finalise,
        /// Issue them as they are.
        Issue,
    }
}

ecad_model::word_enum! {
    /// What a release does when its folder exists.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Existing {
        /// Write only the files that are missing.
        #[strum(serialize = "add-missing")]
        AddMissing,
        /// Write the folder again.
        Replace,
        /// Write a new folder beside it.
        #[strum(serialize = "keep-both")]
        KeepBoth,
    }
}

/// Most characters of a file stem.
pub(crate) const MAX_STEM: usize = 80;
/// Rows per group `prerelease` returns by default, and at most.
pub const DEFAULT_ROWS: usize = 50;
pub const MAX_ROWS: usize = 2000;

/// Said by the slots for a project with no strips, devices, loose wires, cables or connectors.
pub const NO_STRIPS: &str = "No terminal strips in this project.";
pub(crate) const NO_DEVICES: &str = "No devices in this project.";
pub(crate) const NO_WIRES: &str = "No loose wires in this project.";
pub(crate) const NO_CABLES: &str = "No cables in this project.";
pub(crate) const NO_CONNECTORS: &str = "No connectors in this project.";
/// Said for a project that was never saved.
pub const NEEDS_FILE: &str = "The project has no file yet: use Save As first, so the revision is kept with it and the folder has a place.";

/// A group of the pre-release check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Group {
    Errors,
    OpenEnds,
    Orphans,
    Provisional,
    Parts,
    Other,
}

impl Group {
    pub const ALL: [Group; 6] = [Group::Errors, Group::OpenEnds, Group::Orphans, Group::Provisional, Group::Parts, Group::Other];

    /// The JSON and element name (`ecad.release.group.<id>`).
    pub fn id(self) -> &'static str {
        match self {
            Group::Errors => "errors",
            Group::OpenEnds => "open-ends",
            Group::Orphans => "orphans",
            Group::Provisional => "provisional",
            Group::Parts => "parts",
            Group::Other => "other",
        }
    }

    /// The header's words.
    pub fn words(self) -> &'static str {
        match self {
            Group::Errors => "Errors",
            Group::OpenEnds => "Open ends",
            Group::Orphans => "Orphans",
            Group::Provisional => "Provisional",
            Group::Parts => "? parts",
            Group::Other => "Other",
        }
    }
}

/// The group a row shows in: an error in **Errors** whatever its kind, a kind no group is for in **Other**.
pub fn group_of(c: &Check) -> Group {
    if c.severity() == Severity::Error {
        return Group::Errors;
    }
    match c.kind {
        Kind::OpenEnd | Kind::LooseWire | Kind::DrawnAway | Kind::LooksConnected | Kind::PassesPoint | Kind::Unconnected | Kind::CoilOpen => {
            Group::OpenEnds
        }
        Kind::OrphanReference | Kind::LonelyContinuation | Kind::SinglePoint => Group::Orphans,
        Kind::ProvisionalTag | Kind::ProvisionalWires | Kind::Unnumbered => Group::Provisional,
        Kind::NoPart => Group::Parts,
        _ => Group::Other,
    }
}

/// `rows` by group, in [`Group::ALL`] order, each in book order (as `rows` came).
pub fn grouped(rows: &[Check]) -> BTreeMap<Group, Vec<&Check>> {
    let mut out: BTreeMap<Group, Vec<&Check>> = BTreeMap::new();
    for c in rows {
        out.entry(group_of(c)).or_default().push(c);
    }
    out
}

/// Counts by severity in the release check: (errors, warnings, notes). A cable not drawn yet and
/// devices not in their panel yet count as warnings here.
pub fn counts(rows: &[Check]) -> (usize, usize, usize) {
    rows.iter().fold((0, 0, 0), |(e, w, i), c| match c.release_severity() {
        Severity::Error => (e + 1, w, i),
        Severity::Warning => (e, w + 1, i),
        Severity::Note => (e, w, i + 1),
    })
}

/// The file stem's cleaning: `\ / : * ? " < > |` and control characters become `-`; at most
/// [`MAX_STEM`] characters; `project` when nothing is left.
pub fn clean_stem(raw: &str) -> String {
    let s: String = raw.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { '-' } else { c }).take(MAX_STEM).collect();
    let s = s.trim().trim_end_matches('.').trim().to_string();
    if s.is_empty() { "project".into() } else { s }
}

/// `Rev B`.
pub fn folder_name(rev: &str) -> String {
    format!("Rev {rev}")
}

/// What a release's checks did not say, in words: `3 rows ignored; 2 checks off: Unnumbered wires, Open end;
/// 1 potential not checked: L2`. `None` when
/// they said everything.
pub fn left_out_words(left: &ChecksLeftOut) -> Option<String> {
    let ignored = match left.ignored {
        0 => None,
        1 => Some("1 row ignored".to_string()),
        n => Some(format!("{n} rows ignored")),
    };
    let names: Vec<&str> = left.off.iter().map(|k| k.words()).collect();
    let off = match names.as_slice() {
        [] => None,
        [one] => Some(format!("1 check off: {one}")),
        many => Some(format!("{} checks off: {}", many.len(), many.join(", "))),
    };
    let names: Vec<&str> = left.potentials.iter().map(|p| p.as_str()).collect();
    let potentials = match names.as_slice() {
        [] => None,
        [one] => Some(format!("1 potential not checked: {one}")),
        many => Some(format!("{} potentials not checked: {}", many.len(), many.join(", "))),
    };
    let said: Vec<String> = ignored.into_iter().chain(off).chain(potentials).collect();
    (!said.is_empty()).then(|| said.join("; "))
}

/// `checks.csv`: `Severity, Group, Kind, Where, What, Accepted, Ignored, Reason`: the open rows by group, then the ignored
/// ones, then a line for each check that is off and each potential left out.
pub fn checks_table(doc: &Document, listed: &Listed, left: &ChecksLeftOut, accepted: bool) -> Table {
    let word = Cell::word;
    let mut places = Places::new(doc);
    let mut line = |c: &Check, acc: &'static str, ignored: &'static str, reason: &str| {
        let g = group_of(c);
        let which = Cell::said(c.said.clone());
        let head = [word(c.severity().name()), word(g.words()), word(c.kind.words()), Cell::ok(c.locator(&mut places)), which];
        (g, head.into_iter().chain([word(acc), word(ignored), Cell::ok(reason)]).collect::<Vec<_>>())
    };
    let mut out: Vec<(Group, Vec<Cell>)> =
        listed.open.iter().map(|c| line(c, if accepted && c.severity() == Severity::Error { "yes" } else { "" }, "", "")).collect();
    out.sort_by_key(|(g, _)| *g);
    let mut ignored: Vec<_> = listed.ignored.iter().map(|r| line(&r.check, "", "yes", r.reason.as_deref().unwrap_or_default())).collect();
    ignored.sort_by_key(|(g, _)| *g);
    out.extend(ignored);
    let mut rows: Vec<Vec<Cell>> = out.into_iter().map(|(_, r)| r).collect();
    rows.extend(left.off.iter().map(|k| [k.severity().name(), "", k.words(), "", "This check is off", "", "", ""].map(word).to_vec()));
    rows.extend(left.potentials.iter().map(|p| {
        let what = Sentence::new("{potential} is left out of the checks on supplies and joins").with("potential", p.as_str());
        let mut row = ["", "", "Potential not checked", "", "", "", "", ""].map(word);
        row[4] = Cell::said(what);
        row.to_vec()
    }));
    Table { names: Vec::new(), units: Vec::new(), headers: vec!["Severity", "Group", "Kind", "Where", "What", "Accepted", "Ignored", "Reason"], rows }
}

/// The refusal for errors in `rows` without `accept: "errors"`, placed in `doc`.
pub fn errors_refusal(doc: &Document, rows: &[Check]) -> Option<String> {
    let (errors, _, _) = counts(rows);
    errors_refusal_of(doc, errors, rows.iter().find(|c| c.severity() == Severity::Error))
}

/// [`errors_refusal`] from the error count and the first error row in book order.
pub fn errors_refusal_of(doc: &Document, errors: usize, first: Option<&Check>) -> Option<String> {
    if errors == 0 {
        return None;
    }
    let what = first.map(|c| format!(" ({}, {})", c.kind.words(), c.locator(&mut Places::new(doc)))).unwrap_or_default();
    let open = if errors == 1 { "1 error is open".to_string() } else { format!("{errors} errors are open") };
    let it = if errors == 1 { "it" } else { "them" };
    Some(format!("{open}{what}. Fix {it}, or give accept: \"errors\" to release with {it}; checks.csv lists {it}."))
}

/// The refusal of a release that would record more transactions than its caller allows.
pub fn over_budget(needed: usize, budget: usize) -> String {
    let what = if needed == 2 { "Finalise numbering and the issue (2 steps)" } else { "the issue (1 step)" };
    let allowed = match budget {
        0 => "no more steps in this call".to_string(),
        1 => "1 step in this call".to_string(),
        n => format!("{n} steps in this call"),
    };
    format!("Release refused: it records {what}, and the caller allows {allowed}. Nothing was issued or written; call release on its own.")
}

/// The words of a release stopped before the issue.
pub fn stopped(reason: &str) -> String {
    let r = reason.trim_end_matches('.');
    format!("Release stopped: {r}. Nothing was issued or written. Choose another folder, or try again.")
}

/// How many provisional rows the check holds (tags, and the wire-numbers row).
pub fn provisional_count(rows: &[Check]) -> usize {
    rows.iter().filter(|c| matches!(c.kind, Kind::ProvisionalTag | Kind::ProvisionalWires)).count()
}

/// `Nothing has changed since Rev A.` when every step after the last issue up to `head` only
/// edited revision fields: a warning, never a refusal. `tx` reads a step of
/// the ledger; it stops at the first other step.
pub fn unchanged_since<'a>(doc: &Document, head: u64, tx: impl Fn(u64) -> Option<&'a Transaction>) -> Option<ecad_model::Rev> {
    let last = crate::releases::revisions::issued(doc).into_iter().next()?;
    let at = *doc.versions().get(&ecad_model::PointName::Revision(last.rev_value?))?;
    let only_revisions = |t: &Transaction| {
        t.ops.iter().all(|o| match o {
            Op::ModifyProject { before, after } => {
                ecad_model::Project { revisions: Vec::new(), ..before.clone() } == ecad_model::Project { revisions: Vec::new(), ..after.clone() }
            }
            Op::CreateOutputSet { .. } | Op::DeleteOutputSet { .. } | Op::ModifyOutputSet { .. } | Op::SetOutputPage { .. } => true,
            op => crate::releases::revisions::only_ticks_a_report(op),
        })
    };
    let mut seq = at.saturating_add(2);
    while seq <= head {
        let t = tx(seq)?;
        if !only_revisions(t) {
            return None;
        }
        seq += 1;
    }
    last.rev_value
}

/// [`unchanged_since`] in words: `Nothing has changed since Rev A.`
pub fn nothing_changed<'a>(doc: &Document, head: u64, tx: impl Fn(u64) -> Option<&'a Transaction>) -> Option<String> {
    let rev = unchanged_since(doc, head, tx)?;
    Some(format!("Nothing has changed since Rev {}.", doc.project().rev_scheme.show(rev)))
}

// ---------------------------------------------------------------- slots

/// Terminal plan, when the project has strips.
fn terminal_block_plan(_: &Document, o: &ReportModels) -> Option<Table> {
    (!o.strips.is_empty()).then(|| o.terminal_block_plan_csv(None))
}

/// Cable schedule, when the project has cables.
fn cable_schedule(_: &Document, o: &ReportModels) -> Option<Table> {
    (o.cable_count() > 0).then(|| o.cable_schedule_csv())
}

/// Where the rows of a list of the folder come from.
#[derive(Clone, Copy)]
pub enum Rows {
    /// The ready-made report, as the project has it. Written while it is ticked for a release.
    Report(ReportId),
    /// A list that is drawn, not a report: always written.
    Drawn(fn(&Document, &ReportModels) -> Option<Table>),
}

/// A generated list of the folder.
pub struct Slot {
    pub id: &'static str,
    /// After `<stem> Rev B`.
    pub suffix: &'static str,
    pub rows: Rows,
    /// Why there is no list, when the project has nothing to put in it.
    pub missing_why: &'static str,
}

impl Slot {
    /// What its list is called: its file's name after the revision, without the kind of file.
    pub fn name(&self) -> &'static str {
        self.suffix.trim_start().trim_end_matches(".csv")
    }

    /// The table, or `None` with [`Slot::missing_why`] when the project gives none.
    pub fn table(&self, doc: &Document, o: &ReportModels) -> Option<Table> {
        match self.rows {
            Rows::Report(id) if slot_gives(self, doc) => o.listed(doc, id).map(|l| l.file_table()),
            Rows::Report(_) => None,
            Rows::Drawn(build) => build(doc, o),
        }
    }
}

/// The lists again as one Excel workbook, a sheet for each: its id, and what its name ends with ([`Slot::suffix`]).
pub const WORKBOOK: (&str, &str) = ("lists-excel", " lists.xlsx");

/// The generated lists, in folder order. The book, `checks` and the manifest are always written.
pub const LISTS: [Slot; 12] = [
    Slot { id: "bom", suffix: " BOM.csv", rows: Rows::Report(report::PARTS_LIST), missing_why: "" },
    Slot { id: "devices", suffix: " devices.csv", rows: Rows::Report(report::DEVICE_LIST), missing_why: NO_DEVICES },
    Slot { id: "wires", suffix: " wires.csv", rows: Rows::Report(report::WIRE_LIST), missing_why: "" },
    Slot { id: "wire-types", suffix: " wire types.csv", rows: Rows::Report(report::WIRE_TYPES), missing_why: NO_WIRES },
    Slot { id: "cables", suffix: " cables.csv", rows: Rows::Report(report::CABLE_LIST), missing_why: "" },
    Slot { id: "terminals", suffix: " terminals.csv", rows: Rows::Report(report::TERMINAL_LIST), missing_why: NO_STRIPS },
    Slot { id: "terminal-block-plan", suffix: " terminal plan.csv", rows: Rows::Drawn(terminal_block_plan), missing_why: NO_STRIPS },
    Slot { id: "cable-schedule", suffix: " cable schedule.csv", rows: Rows::Drawn(cable_schedule), missing_why: NO_CABLES },
    Slot { id: "connector-plan", suffix: " connector plan.csv", rows: Rows::Report(report::CONNECTOR_PLAN), missing_why: NO_CONNECTORS },
    // ` IO list.csv` (a `/` cannot be in a file name).
    // The node overview, before the I/O list in the book.
    Slot { id: "plc-nodes", suffix: " PLC nodes.csv", rows: Rows::Drawn(plc_nodes), missing_why: crate::plc::sheets::NO_NODES },
    Slot { id: "io-list", suffix: " IO list.csv", rows: Rows::Report(report::IO_LIST), missing_why: crate::plc::iolist::NO_SLOTS },
    Slot { id: "io-test", suffix: " IO test sheet.csv", rows: Rows::Drawn(io_test), missing_why: crate::plc::iolist::NO_SLOTS },
];

/// The slot of the reports a release writes that have none of their own in [`LISTS`].
pub const OTHER_REPORT: &str = "report";

/// Why a report's list is left out while its tick is off.
pub const NOT_TICKED: &str = "Not ticked.";

/// A list of the project a release can write: one of [`LISTS`], or another report.
pub struct ReleaseList {
    /// Its slot: that of [`LISTS`], else [`OTHER_REPORT`].
    pub id: &'static str,
    /// The report it is, with its name; `None` for a drawn list.
    pub report: Option<(ReportId, String)>,
    /// Whether a release writes it.
    pub ticked: bool,
    /// Its file's name after `<stem> Rev B`.
    pub suffix: String,
    slot: Option<&'static Slot>,
}

impl ReleaseList {
    /// What its sheet of the workbook is called.
    pub fn name(&self) -> &str {
        self.suffix.trim_start().trim_end_matches(".csv")
    }

    /// Whether the project has something to put in it.
    pub fn gives(&self, doc: &Document) -> bool {
        self.slot.is_none_or(|s| slot_gives(s, doc))
    }

    pub fn missing_why(&self) -> &'static str {
        self.slot.map_or("", |s| s.missing_why)
    }

    /// The table, or `None` with [`ReleaseList::missing_why`] when the project gives none.
    pub fn table(&self, doc: &Document, o: &ReportModels) -> Option<Table> {
        match (self.slot, &self.report) {
            (Some(slot), _) => slot.table(doc, o),
            (None, Some((id, _))) => o.listed(doc, *id).map(|l| l.file_table()),
            (None, None) => None,
        }
    }
}

/// Every list a release of `doc` can write, ticked or not: [`LISTS`] in folder order, then the other reports.
pub fn lists(doc: &Document) -> Vec<ReleaseList> {
    let of = |slot: &'static Slot| {
        let report = match slot.rows {
            Rows::Report(id) => report::report(doc, id).map(|r| (id, r)),
            Rows::Drawn(_) => None,
        };
        ReleaseList {
            id: slot.id,
            ticked: report.as_ref().is_none_or(|(id, r)| r.released(*id)),
            report: report.map(|(id, r)| (id, r.name.to_string())),
            suffix: slot.suffix.to_string(),
            slot: Some(slot),
        }
    };
    let mut out: Vec<ReleaseList> = LISTS.iter().map(of).collect();
    // No two files of the folder have one name, whatever case they are typed in.
    let mut taken: BTreeSet<String> = out.iter().map(|l| l.suffix.to_lowercase()).collect();
    taken.extend([" checks.csv".to_string(), String::new()]);
    for (id, r) in crate::reports::commands::report::in_order(doc) {
        if out.iter().any(|l| l.report.as_ref().is_some_and(|(have, _)| *have == id)) {
            continue;
        }
        let stem = clean_stem(r.name.as_str());
        let numbered = (2u32..).map(|n| format!(" {stem} {n}.csv"));
        let suffix = std::iter::once(format!(" {stem}.csv")).chain(numbered).find(|s| taken.insert(s.to_lowercase())).unwrap_or_default();
        out.push(ReleaseList { id: OTHER_REPORT, report: Some((id, r.name.to_string())), ticked: r.released(id), suffix, slot: None });
    }
    out
}

/// Whether a report page of `kind` has rows a file can hold: the cover and the network page are drawings.
pub fn page_has_rows(kind: GenKind) -> bool {
    !matches!(kind, GenKind::Cover | GenKind::Network)
}

/// The rows of report page `page` as a table for a file, with the list's name: the list of [`LISTS`] it shows, else the
/// rows as the page lists them. A page of one strip gives that strip's.
///
/// # Errors
/// Why there is no table: the project has nothing to list, or the page has no rows.
pub fn page_table(doc: &Document, page: PageId, o: &ReportPages) -> Result<(std::borrow::Cow<'static, str>, Table), &'static str> {
    use crate::pages::generated::{Laid, kind_of, strip_of};
    const NO_ROWS: &str = "This page has no rows to export.";
    let kind = kind_of(doc, page).ok_or(NO_ROWS)?;
    let slot = match kind {
        GenKind::Cover | GenKind::Network => return Err(NO_ROWS),
        GenKind::TerminalBlocks => "terminal-block-plan",
        GenKind::PlcNodes => "plc-nodes",
        GenKind::IoTest => "io-test",
        GenKind::Report => {
            const GONE: &str = "The report this page shows is no longer in the project.";
            let id = doc.pages().get(&page).and_then(|p| p.kind.report()).ok_or(GONE)?;
            let name = report::report(doc, id).ok_or(GONE)?.name.to_string();
            return o.rows.listed(doc, id).map(|l| (name.into(), l.file_table())).ok_or(GONE);
        }
        GenKind::Contents => return Ok(("Contents".into(), laid_table(Laid::of(doc, page, kind, Some(o))))),
        GenKind::Revisions => return Ok(("Revisions".into(), laid_table(Laid::of(doc, page, kind, Some(o))))),
    };
    let slot = LISTS.iter().find(|s| s.id == slot).ok_or(NO_ROWS)?;
    let table = match strip_of(doc, page) {
        Some(strip) => Some(o.rows.terminal_block_plan_csv(Some(strip))),
        None => slot.table(doc, &o.rows),
    };
    table.map(|t| (slot.name().into(), t)).ok_or(slot.missing_why)
}

/// A page's laid rows as a table: a row that goes on over several lines is one row again.
fn laid_table(l: crate::pages::generated::Laid) -> Table {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut goes_on = false;
    for r in l.rows.into_iter().filter(|r| !r.marks.header) {
        match rows.last_mut().filter(|_| goes_on) {
            Some(last) => {
                for (whole, more) in last.iter_mut().zip(r.cells).filter(|(_, more)| !more.is_empty()) {
                    if !whole.is_empty() {
                        whole.push(' ');
                    }
                    whole.push_str(&more);
                }
            }
            None => rows.push(r.cells),
        }
        goes_on = r.marks.continues;
    }
    Table {
        headers: vec![""; l.cols.len()],
        names: l.cols.into_iter().map(|(name, _)| Some(name)).collect(),
        rows: rows.into_iter().map(|r| r.into_iter().map(Cell::ok).collect()).collect(),
        units: Vec::new(),
    }
}

/// PLC nodes list, when the project has a node or a slot.
fn plc_nodes(doc: &Document, o: &ReportModels) -> Option<Table> {
    crate::plc::sheets::node_csv(doc, &o.plc)
}

/// I/O test sheet, when it has a channel to test.
fn io_test(doc: &Document, o: &ReportModels) -> Option<Table> {
    crate::plc::testsheet::csv_table(doc, o)
}

/// Whether `slot` gives a list for `doc` (the check's Writes line, before anything is built):
/// Lists only when the project has something to put in them.
pub fn slot_gives(slot: &Slot, doc: &Document) -> bool {
    match slot.id {
        "devices" => !doc.devices().is_empty(),
        "terminals" | "terminal-block-plan" => doc.devices().keys().any(|c| crate::terminal_strips::strip_of(doc, *c).is_some()),
        "wire-types" => doc.wires().keys().any(|w| crate::reports::wire_types::is_cut(doc, *w)),
        "cable-schedule" => !doc.cables().is_empty(),
        "connector-plan" => crate::reports::connector_plan::connectors(doc).next().is_some(),
        "io-list" | "io-test" => doc.devices().keys().any(|c| crate::plc::node::has_channels(doc, *c)),
        "plc-nodes" => doc.devices().values().any(crate::plc::is_plc),
        _ => slot.missing_why.is_empty(),
    }
}

/// The tags of the cables in `fan` that still exist (a release manifest's `cable_views`).
pub fn fan_tags(doc: &Document, fan: &BTreeSet<ecad_model::CableId>) -> Vec<String> {
    fan.iter().filter(|k| doc.cables().contains_key(k)).map(|k| crate::cables::cable_title(doc, *k)).collect()
}
