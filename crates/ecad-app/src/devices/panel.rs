//! The **Devices** tab of the Project panel: every
//! device with its tag and description, its function, location, symbols, pages and part; a click
//! on a row shows its first symbol's page and selects all its symbols on that page; the selected
//! device's properties are edited in place through `setprop` (its merge offer
//! included).
//!
//! The rows are the one table's Devices column set ([`crate::devices::list`]): tag and
//! description edit in place (the same `setprop`), the list is patched with the devices a change
//! touched, and selecting symbols on the page selects their rows. This tab is its host until the
//! shell places it.
//!
//! On a panel layout page the list starts with **Not in panel yet** (the devices of the page's enclosure still to
//! place, in tag order) and **No location** (devices with an unset location), each row with its size (`45 × 90`,
//! or `size?` in the flagged colour); a click on one of those rows starts placing its footprint.
//!
//! Excluded: cables, terminals, creating or deleting devices.

use crate::checks::column::Checked as _;
use ecad_text_macros::tr;
use std::collections::BTreeSet;

use ecad_electrical::devices::PROPERTIES;
use ecad_electrical::devices::device_list::DeviceEntry;
use ecad_model::DeviceId;
use ecad_model::objects::report::{DeviceColumn, SortLine};
use eframe::egui::{self, Rect, RichText, Stroke, pos2, vec2};

use ecad_widgets::tokens::Icon;

use crate::devices::list::{self as dl, DevicesSource, NOT_PLACED};
use crate::pages::project_panel::Action;
use crate::reports::to_page::{Aspect, ListPage, OnScreen, Pages};

/// A group's fold chevron.
const CHEVRON: f32 = 10.0;
/// How much further in a group in another group starts, with its rows.
const STEP: f32 = 12.0;
/// The footer's text, two lines.
const FOOTER_TEXT_H: f32 = 30.0;

/// Accessible label of the search field.
pub const SEARCH: &str = "Search Devices";
/// The merge offer's button.
pub const MERGE: &str = "Make it the same device";
/// The clash box's first button, and the header's Renumber.
pub(crate) const SWAP: &str = "Swap";
pub(crate) const RENUMBER: &str = "Renumber…";

/// The accessible label of a device row: `Device -K01: Contactor / relay coil`.
pub(crate) fn device_label(e: &DeviceEntry) -> String {
    tr!(
        "devices.panel.device_e_description",
        e = (e.shown().as_deref().unwrap_or(tr!("devices.panel.no_tag"))).to_string(),
        description = e.description.to_string()
    )
}

/// A property being edited: (device, property key, text).
type Editing = (DeviceId, &'static str, String);

/// The panel's texts.
pub const FIND: &str = "Find a device";
/// Under "Not on a page yet".
pub const PLACE_HINT: &str = "Click one, then the page, or drag it there.";
pub(crate) const FOOTER: &str = "Click goes to it. Edit many at once in Project.";
pub const PROJECT: &str = "Project →";
const NO_LOCATION: &str = "No location";
/// A panel layout page's first group.
pub const NOT_IN_PANEL: &str = "Not in panel yet";
/// Stable ids (author ids) of a panel layout page's two groups.
pub const NOT_IN_PANEL_GROUP: &str = "ecad.devices.group.not_in_panel";
pub const NO_LOCATION_GROUP: &str = "ecad.devices.group.no_location";
/// A device with no size, in the size column.
pub const NO_SIZE: &str = "size?";
/// A device's function is read from the device only (no page or box gives one yet), so the group
/// says where the value is missing.
const NO_FUNCTION: &str = "Function not set on the device";
const NO_FUNCTION_GROUP: &str = "ecad.devices.group.no_function";
/// A list row's height, and how many devices a group shows before "n more".
pub(crate) const DEVICE_ROW_H: f32 = 27.0;
const GROUP_CAP: usize = 8;
/// A row's Place button, and the least room a description is shown in.
const PLACE_BUTTON: f32 = 22.0;
/// The least width of the search with the groupings beside it.
const SEARCH_MIN: f32 = 104.0;
const DESCRIPTION_MIN: f32 = 48.0;
/// The room a tag has before its description, and the gap after a longer one (a sub-part's full name).
const TAG_W: f32 = 52.0;
const TAG_GAP: f32 = 8.0;

/// Where a row's description starts: in one column, or after a tag that reaches past it.
fn after_tag(x: f32, tag: Rect) -> f32 {
    (x + TAG_W).max(tag.right() + TAG_GAP)
}

/// The right-click menu of a device's row. `ready` is whether it has a symbol to place on the page shown, or why not; `plc` what
/// can be done to a PLC node or slot.
fn device_menu(
    resp: &egui::Response, e: &DeviceEntry, writable: bool, on_panel: bool, ready: Result<(), &str>, plc: &crate::plc::menu::Offered,
    out: &mut Vec<Action>,
) {
    use crate::plc::menu::{self, PlcDo};
    let plc = e.is_plc().then_some(plc);
    let of_plc = |ui: &mut egui::Ui, all: &[PlcDo], out: &mut Vec<Action>| {
        let Some(plc) = plc else { return };
        out.extend(all.iter().filter(|what| menu::item(ui, **what, plc.can(e.id, **what))).map(|what| Action::Plc(e.id, *what)));
    };
    crate::pages::project_panel::menu_of(resp, |ui| {
        let item = |ui: &mut egui::Ui, words: &str, can: Result<(), &str>, act: Action, out: &mut Vec<Action>| {
            let r = ui.add_enabled(can.is_ok(), egui::Button::new(words));
            let r = match can {
                Ok(()) => r,
                Err(why) => r.on_disabled_hover_text(why),
            };
            if r.clicked() {
                out.push(act);
                ui.close();
            }
        };
        let edit = if writable { Ok(()) } else { Err(crate::text::label(crate::commands::actions::READ_ONLY)) };
        let drawn = if e.symbols.is_empty() { Err(crate::text::label(NOT_PLACED)) } else { Ok(()) };
        if plc.is_some() {
            of_plc(ui, &[PlcDo::GoTo, PlcDo::Properties], out);
        } else {
            item(ui, tr!("cables.manager.go_to"), drawn, Action::GotoSymbols(e.symbols.iter().map(|x| x.rep).collect()), out);
            item(ui, tr!("commands.actions.properties"), Ok(()), Action::DeviceMenu(e.id, DeviceDo::Properties), out);
        }
        let own_tag = if e.named_in.is_some() { Err(tr!("devices.panel.named_by_another")) } else { edit };
        item(ui, tr!("devices.panel.rename"), own_tag, Action::DeviceMenu(e.id, DeviceDo::Rename), out);
        ui.separator();
        item(ui, tr!("devices.panel.place_its_next_symbol"), ready, Action::PlaceDevice { device: e.id, dragged: false }, out);
        item(ui, tr!("devices.panel.go_to_in_devices"), Ok(()), Action::DeviceMenu(e.id, DeviceDo::InDevices), out);
        let placed = if on_panel { Ok(()) } else { Err(tr!("devices.panel.on_no_panel")) };
        item(ui, tr!("devices.panel.go_to_on_the_panel"), placed, Action::DeviceMenu(e.id, DeviceDo::OnPanel), out);
        ui.separator();
        if plc.is_some() {
            of_plc(ui, &[PlcDo::AddToProject], out);
            ui.separator();
            of_plc(ui, &[PlcDo::Duplicate, PlcDo::Delete], out);
        } else {
            item(ui, tr!("commands.actions.duplicate"), edit, Action::DeviceMenu(e.id, DeviceDo::Duplicate), out);
            item(ui, tr!("commands.actions.delete"), edit, Action::DeviceMenu(e.id, DeviceDo::Delete), out);
        }
    });
}

impl crate::shell::app::App {
    /// Do `what` of a device's right-click menu to device `d`.
    pub(crate) fn device_do(&mut self, d: DeviceId, what: DeviceDo) {
        self.panel.devices.selected = Some(d);
        let row = [crate::workspace::rows::Row::Device(d)];
        match what {
            DeviceDo::Properties => {
                let entry = self.panel.devices.source.row(d).map(|r| r.entry.symbols.iter().map(|x| x.rep).collect::<Vec<_>>());
                match entry.filter(|reps| !reps.is_empty()) {
                    Some(reps) => {
                        let _ = self.goto_symbols(&reps);
                        self.open_inspector();
                    }
                    // With no symbol to pick, its row in Devices has its properties beside it.
                    None => self.show_device_row(d),
                }
            }
            DeviceDo::Rename => {
                let tag = self.read_doc(|doc| ecad_electrical::devices::tags::tag_of(doc, d).unwrap_or_default().to_string()).unwrap_or_default();
                self.open_name_box(crate::shell::app::NameBoxKind::DeviceTag(d), tag);
            }
            DeviceDo::InDevices => self.show_device_row(d),
            DeviceDo::OnPanel => self.show_on_panel(d),
            DeviceDo::Duplicate => self.duplicate_rows(&row),
            DeviceDo::Delete => self.delete_rows(&row),
        }
    }
}

/// How the devices are grouped.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Grouping {
    Type,
    #[default]
    Location,
    Function,
    None,
}

/// What a device's right-click menu does to it, besides going to its symbols and placing the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceDo {
    Properties,
    Rename,
    /// Its row in the Devices workspace.
    InDevices,
    OnPanel,
    Duplicate,
    Delete,
}

impl Grouping {
    pub const ALL: [Grouping; 4] = [Grouping::Type, Grouping::Location, Grouping::Function, Grouping::None];

    /// The tip of its button.
    pub fn label(self) -> &'static str {
        match self {
            Grouping::Type => tr!("devices.panel.by_type"),
            Grouping::Location => tr!("devices.panel.by_location"),
            Grouping::Function => tr!("devices.panel.by_function"),
            Grouping::None => tr!("devices.panel.not_grouped"),
        }
    }

    fn icon(self) -> Icon {
        match self {
            Grouping::Type => Icon::DeviceGrid,
            Grouping::Location => Icon::LocationBox,
            Grouping::Function => Icon::Gear,
            Grouping::None => Icon::WorkspaceLists,
        }
    }
}

/// One drawn line of the list.
#[derive(Debug, Clone, PartialEq)]
enum Line {
    Group {
        key: String,
        name: String,
        /// What it is in words: the entry's description, or the types of the devices under a letter.
        words: String,
        /// How many groups it is in: a location is in those above it.
        depth: usize,
        /// Its devices, those of the groups in it with them.
        count: usize,
        unplaced: bool,
        /// Its stable id (its author id), if it has one; its accessible name is `Group <name>: <count>`.
        access: Option<&'static str>,
    },
    /// A device still to place on the open panel layout page, with its size (`None`: none yet).
    ToPlace {
        at: usize,
        size: Option<String>,
    },
    /// A device, by its index in the list's entries.
    Device {
        at: usize,
        depth: usize,
    },
    More {
        key: String,
        n: usize,
        depth: usize,
    },
    /// Under a long group opened whole: fold it to its first rows again.
    Fewer {
        key: String,
        depth: usize,
    },
    Hint,
}

/// A group's place in the list, and the groups from the top down to it, each with its key and name.
type GroupAt = ((bool, Vec<Vec<(String, u64)>>), Vec<(String, String)>);

/// What the lines were laid out from.
type LaidOut = (Option<(u64, u64)>, String, Grouping, BTreeSet<String>, BTreeSet<String>, Option<PanelGroups>);

/// A device row of a panel layout page's groups: the device and its size text (`None`: no size).
pub type PanelRow = (DeviceId, Option<String>);

/// The groups the Devices list starts with on a panel layout page.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PanelGroups {
    /// The page's location (`+CP1`).
    pub code: String,
    /// **Not in panel yet**: the enclosure's devices with no footprint and not mounted elsewhere, in tag order.
    pub to_place: Vec<PanelRow>,
    /// **No location**: devices with an unset location, no footprint and not mounted elsewhere, in tag order.
    pub no_location: Vec<PanelRow>,
}

impl PanelGroups {
    /// The groups for page `page`, when it is a panel layout page.
    pub fn of(doc: &ecad_model::Document, page: ecad_model::PageId) -> Option<PanelGroups> {
        use ecad_electrical::panel;
        let ecad_model::PageKind::PanelLayout { enclosure, .. } = doc.pages().get(&page)?.kind else { return None };
        let enc = doc.enclosures().get(&enclosure)?;
        let rows = |ids: Vec<DeviceId>| -> Vec<PanelRow> {
            let mut v: Vec<(String, PanelRow)> =
                ids.into_iter().map(|d| (ecad_electrical::devices::tags::tag_words(doc, d), (d, size_text(doc, d)))).collect();
            v.sort_by(|a, b| a.0.cmp(&b.0));
            v.into_iter().map(|(_, r)| r).collect()
        };
        let unset: Vec<DeviceId> = doc
            .devices()
            .iter()
            .filter(|(id, d)| {
                matches!(d.location, ecad_model::document::book::Place::Unset)
                    && doc.sheet_of(**id).is_some_and(|s| s.mounting != Some(ecad_model::objects::panel::Mounting::Elsewhere))
                    && !panel::is_placed(doc, **id)
            })
            .map(|(id, _)| *id)
            .collect();
        Some(PanelGroups { code: panel::checks::code(doc, enc), to_place: rows(panel::to_place(doc, enclosure)), no_location: rows(unset) })
    }
}

/// A device's front size as the list shows it (`45 × 90`), `None` when it has none.
fn size_text(doc: &ecad_model::Document, d: DeviceId) -> Option<String> {
    let f = ecad_electrical::panel::footprint_size(doc, d);
    let n = |v: f64| {
        let r = (v * 10.0).round() / 10.0;
        if r.fract() == 0.0 { format!("{r:.0}") } else { format!("{r}") }
    };
    (!f.placeholder).then(|| format!("{} \u{d7} {}", n(f.size.width.0), n(f.size.height.0)))
}

/// The clash box's ways for a taken tag.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Clash {
    /// The holder is a device, so Swap is offered.
    pub same_kind: bool,
    /// The two can be one device, so Make it the same device is offered.
    pub can_merge: bool,
    /// The next free tag, for **Use -K08**.
    pub next: Option<String>,
}

/// The tab's state.
#[derive(Debug)]
pub struct DevicesPanel {
    /// The texts typed in Properties' own fields (part lines, a node's network).
    pub store: crate::workspace::detail::FieldStore,
    /// The editor is showing a group (a terminal strip): no manufacturer or part number.
    pub(crate) group: bool,
    /// The search text (the table's search field).
    pub filter: String,
    /// The list of every device, kept up to date by `ecad-engine`.
    pub list: ecad_engine::reports::device_list::DeviceList,
    /// The rows as a table source, and the table.
    pub source: DevicesSource,
    pub table: ecad_widgets::table::Table<DeviceId>,
    /// The pages that show the device list.
    pub pages: Pages<DeviceColumn>,
    /// The (project serial, change count) the table was brought up to.
    seen: Option<(u64, u64)>,
    /// The number of what the devices draw that the rows were read with ([`ecad_electrical::circuits::power_view::PowerView::drawn_now`];
    /// `None`: not kept yet).
    drawn: Option<u64>,
    /// The page selection last followed (handles), so the table follows only a new one.
    followed: Vec<ecad_canvas::doc::Handle>,
    pub selected: Option<DeviceId>,
    editing: Option<Editing>,
    /// The grouping, folded groups, groups showing every device, the lines drawn and
    /// what they were laid out from, and a note (a drop on the sheet).
    pub grouping: Grouping,
    pub folded: BTreeSet<String>,
    pub unfolded: BTreeSet<String>,
    lines: Vec<Line>,
    laid_out: Option<LaidOut>,
    pub note: Option<String>,
    /// A refusal of the last property edit, and, for a tag another device holds, the edit to
    /// offer as a merge.
    pub error: Option<(String, Option<(DeviceId, String)>)>,
    /// What the clash box offers with that refusal.
    pub clash: Option<Clash>,
    /// Rows laid out on the last frame (tests: virtualised).
    pub rows_drawn: usize,
    /// On a panel layout page, the groups the list starts with; and the (project serial, change count, page)
    /// they were made from.
    pub panel: Option<PanelGroups>,
    panel_seen: Option<(u64, u64, Option<ecad_model::PageId>)>,
    /// Whether the page shown takes a device's symbols (a panel layout or a report does not).
    page_takes: bool,
    /// The fields the project shows by another name (Settings ▸ Checks): the editor's labels use them.
    names: std::collections::BTreeMap<ecad_model::objects::fields::FieldId, String>,
    /// The descriptions of the project's locations and functions, by key.
    described: std::collections::HashMap<String, String>,
    /// What each type letter stands for in the project's words, by its group (`-K`).
    letters: std::collections::HashMap<String, String>,
}

/// The field a Properties row edits, for its display name.
pub(crate) fn field_of(key: &str) -> Option<ecad_model::objects::fields::FieldId> {
    use ecad_model::objects::fields::FieldId as F;
    match key {
        "description" => Some(F::DeviceDescription),
        "manufacturer" => Some(F::PartMaker),
        "manufacturer_part_no" => Some(F::ManufacturerPartNo),
        "location" => Some(F::DeviceLocation),
        "function" => Some(F::DeviceFunction),
        _ => None,
    }
}

impl Default for DevicesPanel {
    fn default() -> Self {
        let mut table = ecad_widgets::table::Table::new("ecad.devices", tr!("devices.panel.devices"));
        table.empty = tr!("devices.panel.no_devices_yet");
        Self {
            names: Default::default(),
            described: Default::default(),
            letters: Default::default(),
            filter: String::new(),
            list: Default::default(),
            source: Default::default(),
            table,
            pages: Pages::default(),
            seen: None,
            drawn: None,
            followed: Vec::new(),
            selected: None,
            editing: None,
            store: Default::default(),
            group: false,
            grouping: Grouping::default(),
            folded: BTreeSet::new(),
            unfolded: BTreeSet::new(),
            lines: Vec::new(),
            laid_out: None,
            note: None,
            error: None,
            clash: None,
            rows_drawn: 0,
            panel: None,
            panel_seen: None,
            page_takes: false,
        }
    }
}

impl DevicesPanel {
    /// What is chosen on the list now, as a report has it. The device list has columns the table has not, so its own columns
    /// are kept but for those hidden here, with those ticked here after them.
    pub fn chosen(&self) -> OnScreen<DeviceColumn> {
        let sort = self.table.view.sort();
        let sort = sort.and_then(|(col, dir)| Some(SortLine { field: dl::report_column(col)?, descending: dir == ecad_widgets::table::Dir::Desc }));
        let shown = self.table.columns_shown(&self.source);
        let of = |shows: bool, ticked: bool| {
            let cols = ecad_widgets::table::TableSource::columns(&self.source).iter();
            cols.filter(|c| shown.contains(&c.id) == shows && (!ticked || c.off)).filter_map(|c| dl::report_column(c.id)).collect::<Vec<_>>()
        };
        let usual: Vec<DeviceColumn> = self.pages.usual.iter().flat_map(|[usual, _]| &usual.columns).map(|c| c.field).collect();
        let hidden = of(false, false);
        let mut columns: Vec<DeviceColumn> = usual.iter().copied().filter(|c| !hidden.contains(c)).collect();
        columns.extend(of(true, true).into_iter().filter(|c| !usual.contains(c)));
        OnScreen {
            search: self.filter.trim().to_string(),
            filter: Vec::new(),
            sort,
            group: self.table.view.group_by().and_then(dl::report_column).map(Some),
            columns: Some(columns).filter(|c| !c.is_empty() && *c != usual),
        }
    }

    /// What of the choices no page can show, since only the screen has it: a sort or a group by such a column, a chip, or a
    /// device the search finds by more than the words of a column (`k1` finds `-K01`). In words.
    pub(crate) fn left_out(&self) -> Vec<String> {
        use ecad_widgets::table::TableSource;
        let view = &self.table.view;
        let only_here = |col: Option<ecad_widgets::table::ColumnId>| {
            let col = col.filter(|col| dl::report_column(*col).is_none())?;
            let column = self.source.columns().iter().find(|c| c.id == col)?;
            Some(crate::text::label(&column.title).to_string())
        };
        let mut out: Vec<String> = Vec::new();
        out.extend(only_here(view.sort().map(|(col, _)| col)).map(|column| tr!("reports.to_page.sorted_by_screen_only", column = column)));
        out.extend(only_here(view.group_by()).map(|column| tr!("reports.to_page.grouped_by_screen_only", column = column)));
        for (i, chip) in self.source.chips().iter().enumerate().filter(|(i, _)| view.chip_on(*i)) {
            out.push(tr!("reports.to_page.chip_screen_only", chip = crate::text::label(chip).to_string(), n = view.chip_count(i) as u64));
        }
        let low = self.filter.trim().to_lowercase();
        let words = Default::default();
        let has = |k: &DeviceId| {
            let mut cols = self.source.columns().iter().filter(|c| dl::report_column(c.id).is_some());
            cols.any(|c| self.source.cell(*k, c.id).text(&words).to_lowercase().contains(&low))
        };
        if !low.is_empty() && view.visible_keys().iter().any(|k| !has(k)) {
            out.push(tr!("reports.to_page.found_by_more_than_words").to_string());
        }
        out
    }

    /// The page whose choices are nearest to the list's, and how they differ; `None` when a page shows the list as it is, or
    /// no page does.
    pub fn differs(&self) -> Option<(&ListPage<DeviceColumn>, Vec<Aspect>)> {
        let (page, how) = self.pages.nearest(&self.chosen(), |_| true)?;
        (!how.is_empty()).then_some((page, how))
    }

    /// How many lines the Device browser has: heads, devices, and "n more" or "Show fewer".
    pub fn lines_shown(&self) -> usize {
        self.lines.len()
    }

    /// The devices listed now (those the filter matches).
    pub fn entries(&self) -> Vec<DeviceEntry> {
        self.list.entries.iter().filter(|e| self.finds(e)).cloned().collect()
    }

    /// Whether the search finds `e`: a whole location or function finds what is in it and under it.
    fn finds(&self, e: &DeviceEntry) -> bool {
        ecad_electrical::devices::device_list::matches(e, &self.filter) || self.source.row(e.id).is_some_and(|r| r.is_in(&self.filter))
    }

    /// Bring the list and the table up to date: the list through
    /// [`ecad_engine::reports::device_list::DeviceList::sync`] (built whole once, then only the devices a
    /// change touched), the table by the update map of [`crate::devices::list`].
    pub fn sync(&mut self, serial: u64, p: &ecad_engine::Project) {
        let count = p.change_count();
        self.pages.sync((serial, count), p.ledger.document());
        let power = p.kept_power();
        let drawn = power.map(|x| x.drawn_now());
        if self.seen == Some((serial, count)) && self.table.built() && self.drawn == drawn {
            return;
        }
        let since = match self.seen {
            Some((s, n)) if s == serial && self.table.built() => Some(n),
            _ => None,
        };
        let loads = power.map(|x| &**x.loads());
        let (mut changed, touched) = dl::changes(p, since);
        self.list.sync(serial, p);
        let doc = p.ledger.document();
        match &changed {
            ecad_widgets::table::Changed::All => self.source.build(doc, loads, &self.list.entries),
            ecad_widgets::table::Changed::Keys(_) => self.source.patch(doc, loads, &self.list.entries, &touched),
            ecad_widgets::table::Changed::Nothing => {}
        }
        if let Some(now) = power.filter(|_| self.drawn != drawn && changed != ecad_widgets::table::Changed::All) {
            changed = match (self.drawn.and_then(|seen| now.redrawn_since(seen)), changed) {
                // The first currents kept, or too many edits ago: every row is read, and none is marked changed.
                (None, _) => {
                    self.source.build(doc, loads, &self.list.entries);
                    ecad_widgets::table::Changed::All
                }
                (Some(redrawn), changed) => {
                    self.source.redraw(doc, now.loads(), &redrawn);
                    match changed {
                        ecad_widgets::table::Changed::Keys(keys) => {
                            ecad_widgets::table::Changed::Keys(keys.into_iter().chain(redrawn).collect::<BTreeSet<_>>().into_iter().collect())
                        }
                        other if redrawn.is_empty() => other,
                        _ => ecad_widgets::table::Changed::Keys(redrawn.into_iter().collect()),
                    }
                }
            };
        }
        self.drawn = drawn;
        self.names = ecad_electrical::required_fields::renamed(doc);
        use ecad_electrical::locations::designations;
        let entries = [designations::Aspect::Location, designations::Aspect::Function].into_iter().flat_map(|a| designations::entries(doc, a));
        self.described = entries.filter_map(|e| Some((e.key, e.description?))).collect();
        self.letters = doc.settings().letter_words.iter().map(|(l, w)| (format!("-{l}"), w.to_string())).collect();
        self.store.names.clone_from(&self.names);
        self.source.name_columns(&self.names, crate::reports::report::lists(doc));
        self.table.update(&self.source, changed);
        if self.selected.is_some_and(|c| !self.source.contains_key(c)) {
            self.selected = None;
        }
        self.seen = Some((serial, count));
    }

    /// Pick `device`'s row in the table and scroll to it.
    pub(crate) fn go_to(&mut self, device: DeviceId) {
        self.filter.clear();
        self.table.go_to(&self.source, &[device]);
        self.selected = Some(device);
    }

    /// Bring the panel layout page's groups up to date: made again after a change or when another page opens,
    /// `None` on any other page.
    pub fn sync_panel(&mut self, serial: u64, p: &ecad_engine::Project) {
        let key = (serial, p.change_count(), p.active_page());
        if self.panel_seen == Some(key) {
            return;
        }
        self.panel = p.active_page().and_then(|pg| PanelGroups::of(p.ledger.document(), pg));
        self.page_takes = p.active_page().is_some_and(|pg| crate::devices::place::takes_symbols(p.ledger.document(), pg));
        self.panel_seen = Some(key);
    }

    /// The page's selection changed: select the devices it holds symbols of, and scroll to the
    /// first (row ↔ object link). Reads only the selected handles.
    pub fn follow(&mut self, p: &ecad_engine::Project, handles: &[ecad_canvas::doc::Handle]) {
        if self.followed == handles {
            return;
        }
        self.followed = handles.to_vec();
        let doc = p.ledger.document();
        let Some(map) = p.active_page().and_then(|pg| p.pages.get(&pg)).map(|v| &v.map) else { return };
        let mut devices: Vec<DeviceId> = Vec::new();
        for h in handles.iter().take(ecad_engine::properties::props::MAX_LOOKED_AT) {
            let rep = match map.get(*h) {
                Some(ecad_engine::project::Mapped::Item(id)) => doc.representation_of_item(id).map(|(_, r)| r.subject),
                Some(ecad_engine::project::Mapped::Tag(rep) | ecad_engine::project::Mapped::Marker(rep, _)) => {
                    doc.representations().get(&rep).map(|r| r.subject)
                }
                _ => None,
            };
            if let Some(ecad_model::Subject::Device(c)) = rep
                && self.source.contains_key(c)
                && !devices.contains(&c)
            {
                devices.push(c);
            }
        }
        if devices.is_empty() {
            return;
        }
        self.selected = devices.first().copied();
        self.table.reveal(&devices);
    }

    /// The tab is shown again: the next [`DevicesPanel::sync`] builds the list and table whole.
    pub fn invalidate(&mut self) {
        self.list.invalidate();
        self.table.reset();
        self.seen = None;
        self.panel_seen = None;
    }

    /// The panel's contents: search, the grouping, "Not on a page yet"
    /// first, then the devices in their groups, and the footer pointing to Project for editing many
    /// at once. A click on a device shows its first symbol's page and selects its symbols there.
    pub fn show_panel(&mut self, ui: &mut egui::Ui, writable: bool) -> Vec<Action> {
        let mut out = Vec::new();
        let s = ecad_widgets::SHELL;
        let c = ecad_widgets::color;
        let r = ui.max_rect();
        // The search and the four groupings on one line; the groupings go under it in a panel too narrow for both.
        let gap = ecad_widgets::tokens::space::XS;
        let icons = Grouping::ALL.len() as f32 * (ecad_widgets::tokens::size::ICON_BUTTON + gap);
        let beside = ui.available_width() - icons >= SEARCH_MIN;
        let find = |ui: &mut egui::Ui, filter: &mut String, width: f32| {
            ecad_widgets::prim::Field::new(filter, ecad_widgets::prim::FieldKind::Search, crate::text::label(SEARCH))
                .placeholder(crate::text::label(FIND))
                .width(width)
                .show(ui);
        };
        if !beside {
            find(ui, &mut self.filter, ui.available_width());
            ui.add_space(gap);
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            if beside {
                find(ui, &mut self.filter, ui.available_width() - icons);
            }
            for g in Grouping::ALL {
                let on = self.grouping == g;
                if ui.add(ecad_widgets::prim::IconButton::new(g.icon(), g.label()).framed().soft().selected(on)).clicked() {
                    self.grouping = g;
                }
            }
        });
        ui.add_space(ecad_widgets::tokens::space::S);
        // The clash box of a refused tag edit, above the list.
        self.clash_box(ui, &mut out);
        if let Some(n) = &self.note {
            ui.add(egui::Label::new(RichText::new(n).small().color(c(s.text_2))).wrap());
        }
        self.relayout();
        // A card too short for its list, the page bar and the words under them keeps the list.
        let footer_h =
            if ui.available_height() >= crate::pages::project_panel::least_list(ui, self.lines.len(), DEVICE_ROW_H, 44.0) { 44.0 } else { 0.0 };
        let list_h = (ui.available_height() - footer_h).max(DEVICE_ROW_H);
        let lines = std::mem::take(&mut self.lines);
        let mut toggle: Option<String> = None;
        let mut more: Option<String> = None;
        let mut fewer: Option<String> = None;
        let mut goto: Option<DeviceId> = None;
        let mut place: Option<DeviceId> = None;
        let mut next: Option<(DeviceId, bool)> = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut drawn = 0;
        // The row of the picked device, when the pick just changed: its page (or its place in the scroll) is shown.
        let picked_row = self.selected.and_then(|id| {
            lines.iter().position(|l| match l {
                Line::Device { at, .. } | Line::ToPlace { at, .. } => self.list.entries.get(*at).is_some_and(|e| e.id == id),
                _ => false,
            })
        });
        let seen = egui::Id::unique("ecad.devices.list.picked");
        let jump = if ui.data(|d| d.get_temp::<Option<DeviceId>>(seen)) == Some(self.selected) { None } else { picked_row };
        ui.data_mut(|d| d.insert_temp(seen, self.selected));
        let list_id = egui::Id::unique("ecad.devices.list");
        ui.allocate_ui(vec2(ui.available_width(), list_h), |ui| {
            ecad_widgets::paging::list(ui, list_id, lines.len(), DEVICE_ROW_H, jump, |ui, row| {
                // Rows are as wide as the panel (the content never widens it).
                ui.set_max_width(r.width());
                for line in lines.get(row..row + 1).unwrap_or_default() {
                    drawn += 1;
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), DEVICE_ROW_H), egui::Sense::click_and_drag());
                    let p = ui.painter_at(rect);
                    let y = rect.center().y;
                    let body = crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::BODY);
                    let bold = crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::BODY_EMPHASIS);
                    match line {
                        Line::Group { key, name, words, depth, count, unplaced, access } => {
                            let left = rect.left() + *depth as f32 * STEP;
                            let folded = self.folded.contains(key);
                            let chev = Rect::from_center_size(pos2(left + ecad_widgets::tokens::space::M, y), egui::Vec2::splat(CHEVRON));
                            let icon = if folded { Icon::ChevronRight } else { Icon::ChevronDown };
                            ecad_widgets::icons::paint(&p, chev, icon, c(s.text_3));
                            let ink = if *unplaced { c(s.accent_text) } else { c(s.text_2) };
                            let n = if *unplaced { c(s.accent_text) } else { c(s.text_3) };
                            let nr = p.text(pos2(rect.right() - 6.0, y), egui::Align2::RIGHT_CENTER, count.to_string(), body.clone(), n);
                            // The groups it is in are above it, so it shows its own level; the hint and the label say it whole.
                            let whole = ecad_electrical::locations::designations::levels(name);
                            let above = whole.iter().rev().nth(1).filter(|_| *depth > 0).map_or(0, |up| up.len());
                            let room = (nr.left() - left - 26.0).max(0.0);
                            let own = crate::pages::project_panel::cut_text(ui, name.get(above..).unwrap_or(name), &bold, room);
                            let at = p.text(pos2(left + 20.0, y), egui::Align2::LEFT_CENTER, own, bold, ink);
                            let room = nr.left() - at.right() - 2.0 * TAG_GAP;
                            if !words.is_empty() && room > 0.0 {
                                let cut = crate::pages::project_panel::cut_text(ui, words, &body, room);
                                p.text(pos2(at.right() + TAG_GAP, y), egui::Align2::LEFT_CENTER, cut, body, c(s.text_3));
                            }
                            let whole = if words.is_empty() { name.clone() } else { format!("{name} {words}") };
                            let resp = if *depth > 0 || !words.is_empty() { resp.on_hover_text(&whole) } else { resp };
                            if resp.hovered() {
                                p.rect_filled(rect, 0.0, c(s.hover).gamma_multiply(ecad_widgets::tokens::fade::HALF));
                            }
                            let label = tr!("devices.panel.group_name_count", name = whole, count = count.to_string());
                            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
                            if let Some(id) = access {
                                ecad_widgets::prim::author_id(&resp, id);
                            }
                            if resp.clicked() {
                                toggle = Some(key.clone());
                            }
                        }
                        Line::Device { at, depth } => {
                            let Some(e) = self.list.entries.get(*at) else { continue };
                            let picked = self.selected == Some(e.id);
                            if picked {
                                ecad_widgets::prim::picked(&p, rect, 0.0);
                            } else if resp.hovered() {
                                p.rect_filled(rect, 0.0, c(s.hover));
                            }
                            let x = rect.left() + 20.0 + *depth as f32 * STEP;
                            let tag = e.shown().unwrap_or_else(|| tr!("devices.panel.no_tag").to_string());
                            let tag_ink = c(s.text);
                            let tag_at = p.text(pos2(x, y), egui::Align2::LEFT_CENTER, tag, bold.clone(), tag_ink);
                            // Place: what the device has still to draw, or why there is nothing to place.
                            let to_draw = crate::devices::place::next_words(&e.next);
                            let ready = match &e.next {
                                ecad_electrical::devices::next_symbol::Next::None(why) => Err(crate::devices::place::why_words(*why)),
                                _ if !writable => Err(crate::text::label(crate::commands::actions::READ_ONLY)),
                                _ if !self.page_takes => Err(tr!("devices.place.open_a_drawn_page")),
                                _ => Ok(()),
                            };
                            let tag_or_none = e.shown().unwrap_or_else(|| tr!("devices.panel.no_tag").to_string());
                            let name = match &to_draw {
                                Some(w) => tr!("devices.place.place_what", tag = tag_or_none, what = w.clone()),
                                None => tr!("devices.panel.place_device", device = tag_or_none),
                            };
                            let at_right = Rect::from_center_size(pos2(rect.right() - 14.0, y), egui::Vec2::splat(PLACE_BUTTON));
                            let button = ui
                                .scope_builder(egui::UiBuilder::new().max_rect(at_right), |ui| {
                                    ui.add_enabled(ready.is_ok(), ecad_widgets::prim::IconButton::new(Icon::Place, &name))
                                })
                                .inner;
                            let button = match ready {
                                Ok(()) => button,
                                Err(why) => button.on_disabled_hover_text(why),
                            };
                            let edge = at_right.left() - 4.0;
                            let place = e.symbols.first().map(|sym| sym.place.clone()).unwrap_or_default();
                            let pr = p.text(pos2(edge, y), egui::Align2::RIGHT_CENTER, &place, body.clone(), c(s.accent_text));
                            let dx = after_tag(x, tag_at);
                            let room = (pr.left() - dx - 6.0).max(0.0);
                            let undrawn = e.is_unplaced();
                            let label = device_label(e);
                            let resp = if room < DESCRIPTION_MIN {
                                resp.on_hover_text(&label)
                            } else {
                                let desc = crate::pages::project_panel::cut_text(ui, &e.description, &body, room);
                                p.text(pos2(dx, y), egui::Align2::LEFT_CENTER, desc, body, c(s.text_2));
                                resp
                            };
                            let resp = if undrawn && ready.is_ok() { resp.on_hover_text(&name) } else { resp };
                            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, &label));
                            let on_panel = self.source.row(e.id).is_some_and(|r| r.panel == dl::InPanel::Placed);
                            device_menu(&resp, e, writable, on_panel, ready, &self.source.offered, &mut out);
                            // A drag of the row, or of its button, takes the symbol to the page.
                            if ready.is_ok() && (resp.drag_started() || button.drag_started()) {
                                ui.ctx().stop_dragging();
                                next = Some((e.id, true));
                            } else if ready.is_ok() && (button.clicked() || (resp.clicked() && undrawn)) {
                                next = Some((e.id, false));
                            } else if resp.clicked() {
                                goto = Some(e.id);
                            }
                        }
                        Line::ToPlace { at, size } => {
                            let Some(e) = self.list.entries.get(*at) else { continue };
                            let picked = self.selected == Some(e.id);
                            if picked {
                                ecad_widgets::prim::picked(&p, rect, 0.0);
                            } else if resp.hovered() {
                                p.rect_filled(rect, 0.0, c(s.hover));
                            }
                            let x = rect.left() + 20.0;
                            let tag = e.shown().unwrap_or_else(|| tr!("devices.panel.no_tag").to_string());
                            let tag_at = p.text(pos2(x, y), egui::Align2::LEFT_CENTER, tag, bold.clone(), c(s.text));
                            let (text, ink) = match size {
                                Some(t) => (t.clone(), c(s.text_3)),
                                None => (crate::text::label(NO_SIZE).to_string(), c(s.warning)),
                            };
                            let pr = p.text(pos2(rect.right() - 6.0, y), egui::Align2::RIGHT_CENTER, text, body.clone(), ink);
                            let dx = after_tag(x, tag_at);
                            let room = (pr.left() - dx - 6.0).max(0.0);
                            let desc = crate::pages::project_panel::cut_text(ui, &e.description, &body, room);
                            p.text(pos2(dx, y), egui::Align2::LEFT_CENTER, desc, body, c(s.text_2));
                            let label = tr!("devices.panel.place_device", device = device_label(e));
                            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, writable, picked, &label));
                            if resp.clicked() && writable {
                                place = Some(e.id);
                            }
                        }
                        Line::More { key, n, depth } => {
                            let label = tr!("devices.panel.n_more", n = n.to_string());
                            p.text(pos2(rect.left() + 72.0 + *depth as f32 * STEP, y), egui::Align2::LEFT_CENTER, &label, body, c(s.text_3));
                            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
                            if resp.clicked() {
                                more = Some(key.clone());
                            }
                        }
                        Line::Fewer { key, depth } => {
                            let label = tr!("devices.panel.show_fewer");
                            p.text(pos2(rect.left() + 72.0 + *depth as f32 * STEP, y), egui::Align2::LEFT_CENTER, label, body, c(s.text_3));
                            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
                            if resp.clicked() {
                                fewer = Some(key.clone());
                            }
                        }
                        Line::Hint => {
                            p.text(
                                pos2(rect.left() + 20.0, y),
                                egui::Align2::LEFT_CENTER,
                                crate::text::label(PLACE_HINT),
                                crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::SMALL),
                                c(s.text_3),
                            );
                        }
                    }
                }
            });
        });
        self.rows_drawn = drawn;
        self.lines = lines;
        if let Some(k) = toggle
            && !self.folded.remove(&k)
        {
            self.folded.insert(k);
        }
        if let Some(k) = more {
            self.unfolded.insert(k);
        }
        if let Some(k) = fewer {
            self.unfolded.remove(&k);
        }
        if let Some(id) = place {
            self.selected = Some(id);
            out.push(Action::PlaceFootprint(id));
        }
        if let Some((device, dragged)) = next {
            self.selected = Some(device);
            out.push(Action::PlaceDevice { device, dragged });
        }
        if let Some(id) = goto {
            if self.selected != Some(id) {
                self.editing = None;
                self.error = None;
            }
            self.selected = Some(id);
            let reps: Vec<_> = self.list.entries.iter().find(|e| e.id == id).map(|e| e.symbols.iter().map(|x| x.rep).collect()).unwrap_or_default();
            if !reps.is_empty() {
                out.push(Action::GotoSymbols(reps));
            }
        }
        if footer_h == 0.0 {
            return out;
        }
        let foot = Rect::from_min_max(pos2(r.left() - 8.0, (r.bottom() - footer_h).max(r.top())), pos2(r.right() + 8.0, r.bottom()));
        ui.painter().hline(foot.x_range(), foot.top() + 0.5, Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, c(s.line)));
        let inner = foot.shrink2(vec2(ecad_widgets::tokens::space::M, ecad_widgets::tokens::space::S));
        crate::shell::in_rect(ui, inner, "ecad.devices.footer", |ui| {
            ui.horizontal_centered(|ui| {
                let _ = writable;
                let w = (ui.available_width() - 84.0).max(40.0);
                // The words are shown whole or not at all.
                let words = RichText::new(crate::text::label(FOOTER)).small().color(c(s.text_3));
                let laid = egui::WidgetText::from(words.clone()).into_galley(ui, Some(egui::TextWrapMode::Wrap), w, egui::TextStyle::Small);
                if laid.size().y <= FOOTER_TEXT_H {
                    ui.add_sized(vec2(w, FOOTER_TEXT_H), egui::Label::new(words).wrap());
                }
                if ui.add(ecad_widgets::prim::Button::new(crate::text::label(PROJECT)).small()).clicked() {
                    out.push(Action::ProjectDevices);
                }
            });
        });
        out
    }

    /// Lay the lines out again when the list, the search or the grouping changed (not per frame).
    fn relayout(&mut self) {
        let key = (self.seen, self.filter.clone(), self.grouping, self.folded.clone(), self.unfolded.clone(), self.panel.clone());
        if self.laid_out.as_ref() == Some(&key) {
            return;
        }
        let shown: Vec<usize> = self.list.entries.iter().enumerate().filter(|(_, e)| self.finds(e)).map(|(i, _)| i).collect();
        let (unplaced, placed): (Vec<usize>, Vec<usize>) =
            shown.into_iter().partition(|i| self.list.entries.get(*i).is_some_and(ecad_electrical::devices::device_list::DeviceEntry::is_unplaced));
        let mut lines = Vec::new();
        if let Some(g) = &self.panel {
            let index: std::collections::HashMap<DeviceId, usize> = self.list.entries.iter().enumerate().map(|(i, e)| (e.id, i)).collect();
            let groups = [
                (crate::text::label(NOT_IN_PANEL), NOT_IN_PANEL_GROUP, &g.to_place),
                (crate::text::label(NO_LOCATION), NO_LOCATION_GROUP, &g.no_location),
            ];
            for (name, access, rows) in groups {
                let rows: Vec<(usize, Option<String>)> = rows
                    .iter()
                    .filter_map(|(d, size)| index.get(d).map(|at| (*at, size.clone())))
                    .filter(|(at, _)| self.list.entries.get(*at).is_some_and(|e| self.finds(e)))
                    .collect();
                if rows.is_empty() {
                    continue;
                }
                let k = access.to_string();
                lines.push(Line::Group {
                    key: k.clone(),
                    name: name.to_string(),
                    words: String::new(),
                    depth: 0,
                    count: rows.len(),
                    unplaced: true,
                    access: Some(access),
                });
                if !self.folded.contains(&k) {
                    lines.extend(rows.into_iter().map(|(at, size)| Line::ToPlace { at, size }));
                }
            }
        }
        if !unplaced.is_empty() {
            let k = crate::text::label(NOT_PLACED).to_string();
            lines.push(Line::Group {
                key: k.clone(),
                name: crate::text::label(NOT_PLACED).to_string(),
                words: String::new(),
                depth: 0,
                count: unplaced.len(),
                unplaced: true,
                access: None,
            });
            if !self.folded.contains(&k) {
                lines.extend(unplaced.iter().map(|at| Line::Device { at: *at, depth: 0 }));
                lines.push(Line::Hint);
            }
        }
        // A location or function group is its entry's key, so a renamed entry keeps its group and its fold. It is in the
        // groups of the entries above it, in the order of the tree; those with none are last.
        let mut groups: std::collections::BTreeMap<GroupAt, Vec<usize>> = std::collections::BTreeMap::new();
        let place = |name: &str| ecad_electrical::locations::designations::tree_key(name);
        for at in placed {
            let Some(e) = self.list.entries.get(at) else { continue };
            let entry = |shown: &str, none: &str, of: fn(&dl::DeviceRow) -> &Vec<(String, String)>| {
                let path = self.source.row(e.id).map(of).filter(|p| !p.is_empty()).cloned();
                (path.is_none(), path.unwrap_or_else(|| vec![(none.to_string(), shown.to_string())]))
            };
            let (none, path) = match self.grouping {
                Grouping::None => (false, vec![Default::default()]),
                Grouping::Location => entry(crate::text::label(NO_LOCATION), NO_LOCATION_GROUP, |r| &r.location_path),
                Grouping::Function => entry(crate::text::label(NO_FUNCTION), NO_FUNCTION_GROUP, |r| &r.function_path),
                Grouping::Type => {
                    let letter = e.group.strip_prefix('-').map_or_else(|| crate::text::label(&e.group).to_string(), str::to_string);
                    (e.group == ecad_electrical::devices::device_list::NO_TAG, vec![(e.group.clone(), letter)])
                }
            };
            let sort = (none, path.last().map(|(_, name)| place(name)).unwrap_or_default());
            groups.entry((sort, path)).or_default().push(at);
        }
        let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        for ((_, path), ats) in &groups {
            path.iter().for_each(|(k, _)| *counts.entry(k).or_default() += ats.len());
        }
        let flat = self.grouping == Grouping::None;
        let mut last: &[(String, String)] = &[];
        for ((_, path), ats) in &groups {
            let shared = path.iter().zip(last).take_while(|(a, b)| a.0 == b.0).count();
            last = path;
            // A folded group folds the groups in it.
            let shown = path.iter().position(|(k, _)| self.folded.contains(k)).map_or(path.len(), |at| at + 1);
            for (depth, (k, name)) in path.iter().enumerate().take(shown).skip(shared).filter(|_| !flat) {
                let count = counts.get(k.as_str()).copied().unwrap_or_default();
                let words = match self.grouping {
                    Grouping::Type => self.letters.get(k).cloned().unwrap_or_else(|| self.type_words(ats)),
                    _ => self.described.get(k).cloned().unwrap_or_default(),
                };
                lines.push(Line::Group { key: k.clone(), name: name.clone(), words, depth, count, unplaced: false, access: None });
            }
            if path.iter().any(|(k, _)| self.folded.contains(k)) {
                continue;
            }
            let depth = path.len().saturating_sub(1);
            let k = path.last().map(|(k, _)| k.clone()).unwrap_or_default();
            let cap = if flat || self.unfolded.contains(&k) { ats.len() } else { GROUP_CAP };
            lines.extend(ats.iter().take(cap).map(|at| Line::Device { at: *at, depth }));
            if ats.len() > cap {
                lines.push(Line::More { key: k, n: ats.len() - cap, depth });
            } else if !flat && ats.len() > GROUP_CAP {
                lines.push(Line::Fewer { key: k, depth });
            }
        }
        self.lines = lines;
        self.laid_out = Some(key);
    }

    /// The types of the devices `ats`, in words, each once.
    fn type_words(&self, ats: &[usize]) -> String {
        let types = ats.iter().filter_map(|at| self.source.row(self.list.entries.get(*at)?.id)?.device_type);
        types.collect::<BTreeSet<_>>().into_iter().map(crate::text::label).collect::<Vec<_>>().join(", ")
    }

    /// The refusal of a tag edit with its ways: Swap first, then the same
    /// device, then the next free tag.
    pub(crate) fn clash_box(&mut self, ui: &mut egui::Ui, out: &mut Vec<Action>) {
        let Some((msg, offer)) = self.error.clone() else { return };
        let (text, accent) = (ecad_widgets::color(ecad_widgets::SHELL.text), ecad_widgets::color(ecad_widgets::SHELL.accent));
        ui.add(egui::Label::new(RichText::new(&msg).small().color(ui.visuals().warn_fg_color)).wrap());
        if let Some((target, tag)) = offer {
            let Clash { same_kind, can_merge, next } = self.clash.clone().unwrap_or_default();
            ui.horizontal_wrapped(|ui| {
                if same_kind {
                    let swap = egui::Button::new(RichText::new(crate::text::label(SWAP)).small().color(text)).fill(accent);
                    let swap = ui.add(swap);
                    ecad_widgets::prim::author_id(&swap, "ecad.tagclash.swap");
                    if swap.on_hover_text(tr!("devices.panel.exchange_the_two_tags_one_undo")).clicked() {
                        self.error = None;
                        out.push(Action::SetDeviceProperty { component: target, key: "tag", value: tag.clone(), conflict: Some("swap") });
                    }
                }
                if can_merge {
                    let merge = ui.small_button(crate::text::label(MERGE));
                    ecad_widgets::prim::author_id(&merge, "ecad.tagclash.merge");
                    if merge.on_hover_text(tr!("devices.panel.make_this_device_part_of_the")).clicked() {
                        self.error = None;
                        out.push(Action::SetDeviceProperty { component: target, key: "tag", value: tag.clone(), conflict: Some("merge") });
                    }
                }
                let label =
                    next.map_or_else(|| tr!("devices.panel.use_the_next_free").to_string(), |n| tr!("devices.panel.use_n", n = n.to_string()));
                let next = ui.small_button(label);
                ecad_widgets::prim::author_id(&next, "ecad.tagclash.next");
                if next.clicked() {
                    self.error = None;
                    out.push(Action::SetDeviceProperty { component: target, key: "tag", value: tag.clone(), conflict: Some("next") });
                }
            });
        }
        ui.add_space(ecad_widgets::tokens::space::XS);
    }

    /// The tab's contents: Renumber, the table, the selected device's properties. Returns the
    /// actions asked for.
    pub fn show(&mut self, ui: &mut egui::Ui, writable: bool) -> Vec<Action> {
        let mut out = Vec::new();
        ui.horizontal(|ui| {
            // Renumber in the header.
            let renumber = ui.add_enabled(writable, egui::Button::new(RichText::new(crate::text::label(RENUMBER)).small()));
            ecad_widgets::prim::author_id(&renumber, "ecad.devices.renumber");
            if renumber.clicked() {
                out.push(Action::Renumber);
            }
        });
        // The selected device's properties, at the bottom of the tab.
        let editor_h = if self.selected.is_some() { 6.0 * 24.0 + 40.0 } else { 0.0 } + if self.error.is_some() { 60.0 } else { 0.0 };
        let list_h = (ui.available_height() - editor_h).max(ecad_widgets::tokens::size::ROW_TABLE * 4.0);
        let acts = ui
            .allocate_ui(vec2(ui.available_width(), list_h), |ui| {
                ui.set_min_height(list_h);
                self.show_table(ui, writable, true)
            })
            .inner;
        out.extend(acts);
        if let Some(c) = self.selected {
            self.editor(ui, c, writable, true, &mut out);
        }
        out
    }

    /// The selected device's properties (Project ▸ Devices shows them in the right
    /// panel); nothing when no device is selected.
    /// [`Self::show_editor`] for a group (a terminal strip): its tag, description, location and
    /// function; no manufacturer or part number (its terminals carry those).
    pub fn show_group_editor(&mut self, ui: &mut egui::Ui, writable: bool) -> Vec<Action> {
        self.group = true;
        let out = self.show_editor(ui, writable);
        self.group = false;
        out
    }

    pub fn show_editor(&mut self, ui: &mut egui::Ui, writable: bool) -> Vec<Action> {
        let mut out = Vec::new();
        if let Some(c) = self.selected {
            self.editor(ui, c, writable, false, &mut out);
        }
        out
    }

    /// The table alone, with or without its toolbar (Project ▸ Devices draws the
    /// filter in the workspace's head). Returns the actions asked for.
    pub fn show_table(&mut self, ui: &mut egui::Ui, writable: bool, toolbar: bool) -> Vec<Action> {
        use ecad_widgets::table::TableEvent;
        let mut out = Vec::new();
        self.table.toolbar = toolbar;
        self.table.query = self.filter.clone();
        self.table.row_drag = writable;
        let events = self.table.show(ui, &self.source);
        if let Some((d, item)) = self.table.take_menu() {
            // A PLC node's or slot's own come first, then the web addresses.
            let own = self.source.plc_items(d).len();
            match crate::plc::menu::PlcDo::ALL.get(item) {
                Some(what) if item < own => out.push(Action::Plc(d, *what)),
                _ => crate::shell::web::open_item(ui.ctx(), self.source.row(d).map(|r| &r.web), item - own),
            }
        }
        // A row with something to draw is dragged onto the page open beside the table.
        if let Some(d) = self.table.take_dragged()
            && self.page_takes
            && self.source.row(d).is_some_and(|r| !matches!(r.entry.next, ecad_electrical::devices::next_symbol::Next::None(_)))
        {
            ui.ctx().stop_dragging();
            out.push(Action::PlaceDevice { device: d, dragged: true });
        }
        self.filter = self.table.query.clone();
        self.rows_drawn = self.table.rows_drawn;
        // The device's symbols, first first; empty for a device with none.
        let symbols = |s: &DevicesSource, c: DeviceId| s.row(c).map(dl::DeviceRow::symbols).unwrap_or_default();
        for e in events {
            if self.source.asks_checks(&e) {
                continue;
            }
            match e {
                TableEvent::Selected(keys) => {
                    let first = keys.first().copied();
                    if self.selected != first {
                        self.editing = None;
                        self.error = None;
                    }
                    self.selected = first;
                    // One row: its symbols on the page (the first one's page, all of them on it
                    // selected).
                    if let [c] = keys.as_slice() {
                        let reps = symbols(&self.source, *c);
                        if !reps.is_empty() {
                            out.push(Action::GotoSymbols(reps));
                        }
                    }
                }
                TableEvent::GoTo { key, col: dl::PANEL } => {
                    self.selected = Some(key);
                    out.push(Action::DeviceMenu(key, DeviceDo::OnPanel));
                }
                TableEvent::GoTo { key, .. } | TableEvent::Open(key) => {
                    self.selected = Some(key);
                    let reps = symbols(&self.source, key);
                    if !reps.is_empty() {
                        out.push(Action::OpenSymbols(reps));
                    }
                }
                TableEvent::Commit { key, col, value } => {
                    if let Some(k) = self.source.property(key, col).filter(|_| writable) {
                        self.selected = Some(key);
                        out.push(Action::SetDeviceProperty { component: key, key: k, value, conflict: None });
                    }
                }
                TableEvent::Export(what) => crate::workspace::export(ui, what),
                TableEvent::Button { .. } => {}
            }
        }
        out
    }

    /// The selected device's six properties, each a text entry (`ecad_widgets::control::TextEntry`); Enter or
    /// leaving a changed field runs `setprop`, Esc puts it back. `caption` heads it with a rule and
    /// "DEVICE `<tag>`" (beside the table); the Project panel's section header names it instead.
    fn editor(&mut self, ui: &mut egui::Ui, c: DeviceId, writable: bool, caption: bool, out: &mut Vec<Action>) {
        let Some(e) = self.list.entries.iter().find(|e| e.id == c).cloned() else {
            self.selected = None;
            return;
        };
        let (line, dim, text, accent) = (
            ecad_widgets::color(ecad_widgets::SHELL.line),
            ecad_widgets::color(ecad_widgets::SHELL.text_2),
            ecad_widgets::color(ecad_widgets::SHELL.text),
            ecad_widgets::color(ecad_widgets::SHELL.accent),
        );
        if caption {
            ui.add_space(ecad_widgets::tokens::space::XS);
            ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, line));
            ui.add_space(ecad_widgets::tokens::space::XS);
            ui.label(
                RichText::new(tr!("devices.panel.device_e", e = (e.shown().as_deref().unwrap_or(tr!("devices.panel.no_tag"))).to_string()))
                    .small()
                    .strong()
                    .color(dim),
            );
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        if let Some((msg, offer)) = self.error.clone() {
            ui.add(egui::Label::new(RichText::new(&msg).small().color(ui.visuals().warn_fg_color)).wrap());
            // Swap first, then the same device, then the next free tag.
            if let Some((target, tag)) = offer {
                let Clash { same_kind, can_merge, next } = self.clash.clone().unwrap_or_default();
                ui.horizontal(|ui| {
                    if same_kind {
                        let swap = egui::Button::new(RichText::new(crate::text::label(SWAP)).small().color(text)).fill(accent);
                        let swap = ui.add(swap);
                        ecad_widgets::prim::author_id(&swap, "ecad.tagclash.swap");
                        if swap.on_hover_text(tr!("devices.panel.exchange_the_two_tags_one_undo")).clicked() {
                            self.error = None;
                            out.push(Action::SetDeviceProperty { component: target, key: "tag", value: tag.clone(), conflict: Some("swap") });
                        }
                    }
                    if can_merge {
                        let merge = ui.small_button(crate::text::label(MERGE));
                        ecad_widgets::prim::author_id(&merge, "ecad.tagclash.merge");
                        if merge.on_hover_text(tr!("devices.panel.make_this_device_part_of_the")).clicked() {
                            self.error = None;
                            out.push(Action::SetDeviceProperty { component: target, key: "tag", value: tag.clone(), conflict: Some("merge") });
                        }
                    }
                    let label =
                        next.map_or_else(|| tr!("devices.panel.use_the_next_free").to_string(), |n| tr!("devices.panel.use_n", n = n.to_string()));
                    let next = ui.small_button(label);
                    ecad_widgets::prim::author_id(&next, "ecad.tagclash.next");
                    if next.clicked() {
                        self.error = None;
                        out.push(Action::SetDeviceProperty { component: target, key: "tag", value: tag.clone(), conflict: Some("next") });
                    }
                });
            }
        }
        // The Fixed box beside the tag; greyed for a provisional tag.
        let provisional = e.tag_state.is_provisional();
        let mut fixed = e.tag_state == ecad_model::naming::tag::TagState::Fixed;
        let can = writable && e.tag.is_some() && !provisional;
        let r = ui.add_enabled_ui(can, |ui| ecad_widgets::prim::Checkbox::new(&mut fixed, tr!("devices.list.fixed")).show(ui)).inner;
        ecad_widgets::prim::author_id(&r, "ecad.props.tagfixed");
        let r = if provisional { r.on_disabled_hover_text(tr!("devices.panel.a_provisional_tag_can_t_be")) } else { r };
        if r.changed() {
            out.push(Action::SetDeviceProperty {
                component: c,
                key: ecad_model::naming::tag::TAG_KEY,
                value: serde_json::to_string(&ecad_model::naming::tag::TagSlot::of_text(
                    e.tag.as_deref(),
                    if fixed { ecad_model::naming::tag::TagState::Fixed } else { ecad_model::naming::tag::TagState::Automatic },
                ))
                .unwrap_or_default(),
                conflict: None,
            });
        }
        // Where a blank value comes from: the location box the device is drawn in.
        let derived_location = self.source.row(c).map(|r| r.location.clone()).filter(|l| !l.trim().is_empty());
        for (i, (key, name)) in PROPERTIES.iter().enumerate() {
            if self.group && matches!(*key, "manufacturer" | "manufacturer_part_no") {
                continue;
            }
            let stored = e.properties.get(i).cloned().flatten().unwrap_or_default();
            let mine = self.editing.as_ref().filter(|(d, k, _)| *d == c && k == key);
            let mut text = mine.map_or_else(|| stored.clone(), |(_, _, x)| x.clone());
            let (placeholder, hint) = match *key {
                "tag" if provisional => (String::new(), "provisional"),
                "tag" if e.tag_state == ecad_model::naming::tag::TagState::Fixed => (String::new(), "fixed"),
                "location" if stored.is_empty() => {
                    (derived_location.clone().unwrap_or_default(), if derived_location.is_some() { tr!("devices.panel.from_box") } else { "" })
                }
                _ => (String::new(), ""),
            };
            // A field the project renamed is labelled by that name, as typed.
            let shown = field_of(key).and_then(|f| self.names.get(&f)).map_or_else(|| crate::text::label(name).to_string(), Clone::clone);
            let label = tr!("devices.panel.name_field", name = shown.clone());
            let field = ui
                .add_enabled_ui(writable, |ui| {
                    ecad_widgets::control::row(ui, &shown, |ui| {
                        ecad_widgets::control::TextEntry::new(&mut text, &label)
                            .id(egui::Id::unique(("ecad.devices.prop", *key)))
                            .placeholder(&placeholder)
                            .hint(hint)
                            .bold(*key == "tag")
                            .show(ui)
                    })
                })
                .inner;
            if field.changed() {
                self.editing = Some((c, key, text.clone()));
            }
            if field.lost_focus() && self.editing.as_ref().is_some_and(|(d, k, _)| *d == c && k == key) {
                let esc = crate::shell::keys::escape_pressed(ui.ctx());
                let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                // The key that ended the edit is the field's, not the command line's.
                ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
                crate::shell::keys::take_escape(ui.ctx());
                let edited = self.editing.take().map(|(_, _, x)| x).unwrap_or_default();
                if !esc && edited.trim() != stored.trim() {
                    let _ = enter;
                    out.push(Action::SetDeviceProperty { component: c, key, value: edited, conflict: None });
                }
            }
        }
    }

    /// The app reports a refused property edit; a tag held by another device offers the merge.
    pub fn refused(&mut self, c: DeviceId, key: &str, value: &str, refusal: crate::AppError) {
        let taken = refusal.tag_taken().filter(|_| key == "tag");
        let offer = taken.map(|_| (c, value.to_string()));
        self.clash = taken.map(|t| Clash { same_kind: t.same_kind(), can_merge: t.can_merge, next: t.next.clone() });
        // The command's ways forward name its JSON parameter; here the buttons are the ways, so
        // only the first sentence is shown.
        let message = taken.map_or_else(|| refusal.to_string(), ecad_electrical::TagTaken::first_sentence);
        // The refusal shows under the table's cell too, and the cell reverts.
        if let Some(col) = dl::column_of(key) {
            self.table.refuse(c, col, message.clone());
        }
        self.error = Some((message, offer));
    }
}
