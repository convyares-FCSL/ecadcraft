//! Devices ▸ Structure: the project's locations (`+CP1`) and functions (`=PUMP`), each list a panel on the backdrop, side
//! by side. An entry shows its own tag, and stands under the entry it is in; an entry with others under it folds. A tag
//! and a description are typed in their cells: a tag changes that level only, a path makes its levels.
//! The description is the one in the language the project prints in; Properties has those in its other languages too.
//!
//! # Changing the tree
//! A right-click on an entry, or the Menu key, offers what can be done with it: add under or beside it, move it up a level,
//! under the one above it or anywhere (**Move to…**), merge, make it the project's default, show its devices, remove it. A
//! row dropped on another goes under it, and dropped above or below the rows goes to the top level. A move takes what is
//! under the entry along. The ribbon's buttons and the keys ([`list::KEYS`]) act on the list last clicked in. Each of these
//! runs one registered command and is one undo step. Removing an entry with others under it asks once, over the list.
//!
//! **Update map:** the rows are the kept copy ([`crate::settings::designations::rows`]), read again only after a commit that
//! could change them; a location's enclosure is read when the change count moves. A list is laid out again only when one of
//! them, a fold or the search changes.

mod list;

use crate::checks::column::Checked as _;
use std::collections::HashMap;
use std::sync::Arc;

use ecad_electrical::language::{Language, Prints};
use ecad_electrical::locations::commands::designations::{
    AddParams, DesignationRow, Designationadd, Designationedit, Designationmerge, Designationmove, Designationremove, DesignationsReply, EditParams,
    MergeParams, MoveParams, RemoveParams,
};
use ecad_electrical::locations::designations::{Aspect, Entry};
use ecad_electrical::pages::commands::props::{Projectprops, ProjectpropsParams};
use ecad_model::Word;
use ecad_text_macros::{en, tr};
use ecad_widgets::prim::{Button, Kind};
use ecad_widgets::table::{Changed, Table, TableEvent};
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Rect};

use crate::commands::ribbon::StructureRun;
use crate::inspector::fields::{TreeBox, TreePicked, tree_select};
use crate::reports::report::{DASH, Lists};
use crate::shell::app::App;
use crate::shell::ribbon::Greyed;
use crate::workspace::panels::Stack;
use list::{DESCRIPTION, EntryId, Housing, List, TAG};

/// What is being given over a list, for the entry it is about.
#[derive(Debug, Clone, PartialEq)]
enum Asking {
    /// A new entry's tag, typed; `under` an entry, or at the top level.
    Add { under: Option<EntryId>, tag: String },
    /// Where an entry goes, picked from the list.
    MoveTo { entry: EntryId, opening: bool },
    /// The entry it is merged into, picked from the list.
    MergeInto { entry: EntryId, opening: bool },
    /// Whether an entry goes with everything under it.
    Remove { entry: EntryId, opening: bool },
}

/// One change, run as its command.
enum Change {
    Add(AddParams),
    Edit(EditParams),
    Move { entry: String, under: Option<String> },
    Merge { entry: String, into: String },
    Remove { entry: String, with_all: bool },
    RemoveUnused,
    Default(String),
}

/// Devices ▸ Structure's state.
#[derive(Debug)]
pub struct StructureView {
    lists: [List; 2],
    tables: [Table<EntryId>; 2],
    stacks: [Stack; 2],
    /// The list last clicked in: the ribbon acts on it.
    focus: usize,
    asking: Option<(Aspect, Asking)>,
    focus_entry: bool,
    error: Option<String>,
    /// What the last change did besides what was asked for, and what is still to be announced.
    note: Option<String>,
    said: Option<String>,
    /// The entry a change was about, to show and pick once the lists have it.
    follow: Option<(Aspect, EntryId)>,
    /// The rows, the change count and whether the project could be changed, as last taken.
    rows: Arc<DesignationsReply>,
    seen: Option<(u64, bool)>,
    /// The language the project prints in.
    language: Language,
}

fn at(a: Aspect) -> usize {
    match a {
        Aspect::Location => 0,
        Aspect::Function => 1,
    }
}

const ASPECTS: [Aspect; 2] = [Aspect::Location, Aspect::Function];

impl Default for StructureView {
    fn default() -> Self {
        let table = |id: &'static str, name: &'static str, empty: &'static str| {
            let mut t = Table::new(id, name);
            t.toolbar = false;
            t.empty = empty;
            t.row_drop = true;
            t
        };
        Self {
            lists: ASPECTS.map(List::of),
            tables: [
                table("ecad.structure.locations", "locations", tr!("devices.structure.no_locations_yet_add_one_or")),
                table("ecad.structure.functions", "functions", tr!("devices.structure.no_functions_yet_add_one_or")),
            ],
            stacks: [Stack::new(1), Stack::new(1)],
            focus: 0,
            asking: None,
            focus_entry: false,
            error: None,
            note: None,
            said: None,
            follow: None,
            rows: Arc::default(),
            seen: None,
            language: Language::default(),
        }
    }
}

impl StructureView {
    /// Bring the marks of both lists up to date; the entry whose checks were asked for.
    pub(crate) fn follow_marks(
        &mut self, doc: &ecad_model::Document, marks: Option<&ecad_electrical::checks::marks::Marks>,
    ) -> Option<crate::checks::column::Asked> {
        let [locations, functions] = &mut self.lists;
        let [of_locations, of_functions] = &mut self.tables;
        let asked = crate::checks::column::follow(of_locations, locations, doc, marks);
        asked.or(crate::checks::column::follow(of_functions, functions, doc, marks))
    }

    fn picked_id(&self) -> Option<EntryId> {
        let t = &self.tables[self.focus];
        t.selection.cursor().or_else(|| t.selection.keys().iter().next().copied()).filter(|id| self.lists[self.focus].index(*id).is_some())
    }

    /// Pick row `row` of list `list` (0 locations, 1 functions), as a click on it does.
    pub fn pick(&mut self, list: usize, row: usize) {
        if let Some((t, id)) = self.tables.get_mut(list).zip(self.lists.get(list).and_then(|l| l.id(row))) {
            t.selection.click(id);
            self.focus = list;
        }
    }

    /// The entries of `a`, folded away or not, in the list's order.
    pub fn entries(&self, a: Aspect) -> &[DesignationRow] {
        &self.lists[at(a)].rows
    }

    /// The table of `a`'s list.
    pub fn table(&self, a: Aspect) -> &Table<u128> {
        &self.tables[at(a)]
    }

    /// The refusal shown over the list last clicked in, if any.
    pub fn refusal(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The picked entry of the list last clicked in.
    pub(crate) fn picked(&self) -> Option<(Aspect, &DesignationRow)> {
        self.picked_id().and_then(|id| self.lists[self.focus].row(id)).map(|r| (ASPECTS[self.focus], r))
    }

    fn ask(&mut self, a: Aspect, asking: Asking) {
        self.focus = at(a);
        self.asking = Some((a, asking));
        self.focus_entry = true;
    }

    /// Lay list `i` out in its table again.
    fn laid_out(&mut self, i: usize) {
        // A tree keeps its own order, whatever a flat list was sorted by.
        if self.lists[i].nested() && self.tables[i].view.sort().is_some() {
            self.tables[i].view.set_sort(&self.lists[i], None);
        }
        self.tables[i].update(&self.lists[i], Changed::All);
    }

    /// Fold entry `id` of list `i`, or unfold it; what was picked under it gives way to it.
    fn fold(&mut self, i: usize, id: EntryId) {
        let picked = self.tables[i].selection.cursor();
        let instead = self.lists[i].fold(id, picked);
        self.laid_out(i);
        if let Some(id) = instead {
            self.tables[i].selection.click(id);
        }
    }

    /// Unfold down to entry `id` of `a`'s list, pick it and bring it into view.
    fn show_entry(&mut self, a: Aspect, id: EntryId, with_all: bool) {
        let i = at(a);
        if self.lists[i].open_to(id, with_all) {
            self.laid_out(i);
        }
        self.focus = i;
        self.tables[i].selection.set([]);
        self.tables[i].reveal(&[id]);
    }

    /// Take the project's rows as they are now, and where it changed its enclosures and what its user fields offer.
    fn take(&mut self, rows: Arc<DesignationsReply>, moved: Option<(HashMap<EntryId, Housing>, Lists)>, seen: Option<(u64, bool)>) {
        let writable = seen.is_some_and(|s| s.1);
        for (i, a) in ASPECTS.into_iter().enumerate() {
            let (housing, lists) = moved.as_ref().filter(|_| a == Aspect::Location).map(|(h, l)| (h, l)).unzip();
            let l = &self.lists[i];
            let same = l.rows.as_slice() == rows.entries(a)
                && housing.is_none_or(|h| *h == l.housing)
                && lists.is_none_or(|x| *x == l.lists)
                && l.writable == writable;
            if same && self.tables[i].built() {
                continue;
            }
            let housing = housing.cloned().unwrap_or_else(|| l.housing.clone());
            self.lists[i].writable = writable;
            if let Some(lists) = lists {
                self.lists[i].lists.clone_from(lists);
            }
            self.lists[i].fill(rows.entries(a), housing);
            self.laid_out(i);
        }
        self.rows = rows;
        self.seen = seen;
        let gone = |(a, asking): &(Aspect, Asking)| {
            let of = match asking {
                Asking::Add { under, .. } => *under,
                Asking::MoveTo { entry, .. } | Asking::MergeInto { entry, .. } | Asking::Remove { entry, .. } => Some(*entry),
            };
            of.is_some_and(|id| self.lists[at(*a)].index(id).is_none())
        };
        if self.asking.as_ref().is_some_and(gone) {
            self.asking = None;
        }
        if let Some((a, id)) = self.follow.take() {
            self.show_entry(a, id, false);
        }
    }
}

fn edit(a: Aspect, key: &str) -> EditParams {
    EditParams { aspect: a, key: Some(key.to_string()), tag: None, to: None, new_tag: None, description: None, language: None, user: None }
}

impl App {
    /// Whether Devices ▸ Structure is shown.
    pub fn structure_shown(&self) -> bool {
        self.project_open()
            && self.shell.state.workspace == crate::shell::Workspace::Devices
            && self.shell.state.tab() == crate::shell::Tab::Structure
    }

    /// Go to Devices \u{25b8} Structure (leaving Settings and Home); with `add`, ready to type a new entry of
    /// that list.
    pub fn open_structure(&mut self, add: Option<Aspect>) {
        self.close_settings();
        self.set_home(false);
        self.set_workspace(crate::shell::Workspace::Devices);
        self.shell.state.set_tab(crate::shell::Tab::Structure);
        if let Some(a) = add {
            self.shell.structure.ask(a, Asking::Add { under: None, tag: String::new() });
        }
    }

    /// Whether a Structure command can run now, and why not.
    pub(crate) fn structure_run_enabled(&mut self, run: StructureRun) -> Result<(), Greyed> {
        if !self.project_open() {
            return Err(Greyed::from(tr!("shell.ribbon.open_a_project").to_string()));
        }
        if !self.writable() {
            return Err(Greyed::from(crate::text::label(crate::commands::actions::READ_ONLY).to_string()));
        }
        let v = &self.shell.structure;
        match run {
            StructureRun::AddLocation | StructureRun::AddFunction => Ok(()),
            StructureRun::RemoveUnused if v.lists[v.focus].rows.iter().any(|r| r.unused) => Ok(()),
            StructureRun::RemoveUnused => Err(Greyed::from(tr!("devices.structure.every_entry_is_used").to_string())),
            _ => match v.picked_id() {
                None => Err(Greyed::from(tr!("devices.structure.pick_a_location_or_a_function").to_string())),
                Some(id) => v.lists[v.focus].greyed(run, id).map_or(Ok(()), |why| Err(Greyed::from(why))),
            },
        }
    }

    /// Run a Structure command: a ribbon button, a row's menu item or a key. One about an entry acts on the picked one.
    pub(crate) fn structure_run(&mut self, run: StructureRun) {
        let v = &mut self.shell.structure;
        v.error = None;
        v.note = None;
        v.asking = None;
        let a = ASPECTS[v.focus];
        let change = match run {
            StructureRun::AddLocation => return v.ask(Aspect::Location, Asking::Add { under: None, tag: String::new() }),
            StructureRun::AddFunction => return v.ask(Aspect::Function, Asking::Add { under: None, tag: String::new() }),
            StructureRun::RemoveUnused => Change::RemoveUnused,
            _ => {
                let Some(id) = v.picked_id() else { return };
                let list = &v.lists[v.focus];
                let Some(r) = list.row(id) else { return };
                if let Some(why) = list.greyed(run, id) {
                    v.error = Some(why);
                    return;
                }
                let key_of = |to: Option<EntryId>| to.and_then(|p| list.row(p)).map(|p| p.key.clone());
                let moved = |to: Result<Option<EntryId>, Greyed>| to.ok().map(|to| Change::Move { entry: r.key.clone(), under: key_of(to) });
                let change = match run {
                    StructureRun::AddUnder => return v.ask(a, Asking::Add { under: Some(id), tag: String::new() }),
                    StructureRun::AddBeside => {
                        let under = r.parent.as_deref().and_then(ecad_model::hex_id);
                        return v.ask(a, Asking::Add { under, tag: String::new() });
                    }
                    StructureRun::MoveTo => return v.ask(a, Asking::MoveTo { entry: id, opening: true }),
                    StructureRun::Merge => return v.ask(a, Asking::MergeInto { entry: id, opening: true }),
                    StructureRun::MoveUp => moved(list.up(id)),
                    StructureRun::MoveUnder => moved(list.under(id)),
                    StructureRun::MakeDefault => Some(Change::Default(r.designation.clone())),
                    StructureRun::ShowDevices => {
                        let tag = r.designation.clone();
                        return self.show_devices_of(&tag);
                    }
                    // What goes with it is shown while it is asked.
                    StructureRun::Remove if list.index(id).is_some_and(|i| list.branch(i).len() > 1) => {
                        v.show_entry(a, id, true);
                        return v.ask(a, Asking::Remove { entry: id, opening: true });
                    }
                    StructureRun::Remove => Some(Change::Remove { entry: r.key.clone(), with_all: false }),
                    StructureRun::AddLocation | StructureRun::AddFunction | StructureRun::RemoveUnused => None,
                };
                let Some(change) = change else { return };
                change
            }
        };
        self.structure_change(a, change);
    }

    /// The keys of the picked entry while its list has the keyboard. A key that can do nothing says why over the list.
    pub(crate) fn structure_keys(&mut self, ctx: &egui::Context) {
        let v = &self.shell.structure;
        let id = v.tables[v.focus].id();
        if !self.structure_shown() || v.picked_id().is_none() || !ctx.memory(|m| m.has_focus(id)) {
            return;
        }
        for (key, run) in list::KEYS {
            if crate::shell::keymap::take(ctx, key) {
                self.structure_run(run);
            }
        }
    }

    /// Run `change` on `a`'s list as its command: one undo step. What it was about is shown and picked after it.
    fn structure_change(&mut self, a: Aspect, change: Change) {
        let mut said = None;
        let mut note = None;
        let done = match change {
            Change::Add(p) => self.call::<Designationadd>(p).map(|r| Some(r.key)),
            Change::Edit(p) => self.call::<Designationedit>(p).map(|r| Some(r.key)),
            Change::Move { entry, under } => self.call::<Designationmove>(MoveParams { aspect: a, from: entry, parent: Some(under) }).map(|r| {
                said = Some(tr!("devices.structure.now_name", name = r.designation));
                Some(r.key)
            }),
            Change::Merge { entry, into } => self.call::<Designationmerge>(MergeParams { aspect: a, from: entry, into }).map(|r| {
                // The two picked are what was asked for; the entries under them that shared a tag are said.
                let others: Vec<String> = r.merged.iter().skip(1).map(|p| format!("{} \u{2192} {}", p.from, p.into)).collect();
                note = (!others.is_empty()).then(|| tr!("devices.structure.also_merged", list = others.join(", ")));
                Some(r.key)
            }),
            Change::Remove { entry, with_all } => {
                let children = with_all.then_some(true);
                let p = RemoveParams { aspect: Some(a), key: Some(entry), tag: None, children, unused: None };
                self.call::<Designationremove>(p).map(|_| None)
            }
            Change::RemoveUnused => {
                let p = RemoveParams { aspect: Some(a), key: None, tag: None, children: None, unused: Some(true) };
                self.call::<Designationremove>(p).map(|_| None)
            }
            Change::Default(name) => {
                let p = match a {
                    Aspect::Location => ProjectpropsParams { location: Some(Some(name)), ..ProjectpropsParams::default() },
                    Aspect::Function => ProjectpropsParams { function: Some(Some(name)), ..ProjectpropsParams::default() },
                };
                self.call::<Projectprops>(p).map(|_| None)
            }
        };
        let v = &mut self.shell.structure;
        v.note = note;
        v.said = said;
        match done {
            Ok(key) => {
                v.error = None;
                v.follow = key.as_deref().and_then(ecad_model::hex_id).map(|id| (a, id));
            }
            Err(e) => v.error = Some(crate::AppError::from(e).to_string()),
        }
    }

    /// Bring the two lists up to date.
    fn structure_sync(&mut self, ctx: &egui::Context) {
        let rows = crate::settings::designations::rows(self, ctx);
        let writable = self.writable();
        let Some(p) = self.project.clone() else { return };
        let seen = p.read(&mut self.cad.session, |p, _| p.change_count()).ok().map(|n| (n, writable));
        let v = &self.shell.structure;
        let moved = v.seen != seen;
        if !moved && Arc::ptr_eq(&v.rows, &rows) && v.follow.is_none() {
            return;
        }
        if moved {
            self.shell.structure.language = p.read(&mut self.cad.session, |p, _| Language::of(p.ledger.document())).unwrap_or_default();
        }
        let moved = moved.then(|| {
            let numbers: HashMap<ecad_model::PageId, &str> = self.panel.rows().iter().map(|r| (r.id, r.number.as_str())).collect();
            p.read(&mut self.cad.session, |p, _| (housing(p.ledger.document(), &numbers), crate::reports::report::lists(p.ledger.document())))
                .unwrap_or_default()
        });
        self.shell.structure.take(rows, moved, seen);
    }

    /// Devices ▸ Structure: the two lists side by side.
    pub(crate) fn structure_view(&mut self, ui: &mut egui::Ui, main: Rect) {
        if !self.project_open() {
            return;
        }
        self.structure_sync(ui.ctx());
        self.follow_marks();
        crate::shell::fill(ui, main, ecad_widgets::SHELL.backdrop);
        let half = (main.width() - space::M) / 2.0;
        let mut todo: Vec<Todo> = Vec::new();
        for (i, a) in ASPECTS.into_iter().enumerate() {
            let rect = Rect::from_min_size(egui::pos2(main.left() + i as f32 * (half + space::M), main.top()), egui::vec2(half, main.height()));
            crate::shell::in_rect(ui, rect, ["ecad.structure.locations", "ecad.structure.functions"][i], |ui| {
                panel(ui, &mut self.shell.structure, a, &mut todo);
            });
        }
        for t in todo {
            match t {
                Todo::Change(a, c) => self.structure_change(a, c),
                Todo::Run(r) => self.structure_run(r),
                Todo::Page(page) => {
                    let _ = self.show_page(page);
                }
            }
        }
        if let Some(said) = self.shell.structure.said.take() {
            ecad_widgets::live::announce(ui.ctx(), &said);
        }
    }

    /// Devices ▸ Devices, searched for `tag`: the devices with that location or function.
    pub fn show_devices_of(&mut self, tag: &str) {
        self.shell.state.set_tab(crate::shell::Tab::Devices);
        self.panel.devices.filter = tag.to_string();
    }

    /// The picked entry, as Properties shows it: a grouping, its Identity and what has it.
    pub(crate) fn structure_detail(&self) -> Option<crate::workspace::detail::Detail> {
        use crate::workspace::detail::{About, Detail, FieldEdit, FieldOn, Go, Section, kind_line, read};
        let v = &self.shell.structure;
        let (a, r) = v.picked()?;
        let on = FieldOn::Description(a, v.picked_id()?);
        let described = |l: Language, label: &str, placeholder: &str| FieldEdit {
            label: label.to_string(),
            on: on.clone(),
            key: l.word(),
            value: r.descriptions.get(&l).cloned().unwrap_or_default(),
            choices: &[],
            placeholder: placeholder.to_string(),
        };
        let kind = match a {
            Aspect::Location => tr!("cables.editor.location"),
            Aspect::Function => tr!("cables.editor.function"),
        };
        let devices = format!("{} {}", r.devices, tr!("devices.structure.devices"));
        let mut sections = vec![Section {
            title: tr!("cables.editor.identity"),
            props: vec![read(en!("settings.designations.tag"), r.tag.clone()).hint_text(tr!("plc.detail.set_in_the_table")).bold()],
            fields: vec![described(v.language, tr!("cables.editor.description"), r.description.as_deref().unwrap_or_default())],
            ..Section::default()
        }];
        // Once the project has a description in another language than the one it prints in.
        if ASPECTS.iter().any(|a| v.entries(*a).iter().any(|r| r.descriptions.keys().any(|l| *l != v.language))) {
            let others = || Language::ALL.iter().copied().filter(|l| *l != v.language);
            let name = |l: Language| crate::languages::Language::of_drawing(l).name();
            sections.push(Section {
                title: tr!("devices.structure.other_languages"),
                folded: true,
                hint: others().filter(|l| r.descriptions.contains_key(l)).map(name).collect::<Vec<_>>().join(", "),
                fields: others().map(|l| described(l, name(l), "")).collect(),
                ..Section::default()
            });
        }
        let housing = v.picked_id().filter(|_| a == Aspect::Location).and_then(|id| v.lists[0].housing.get(&id));
        if a == Aspect::Location {
            sections.push(Section {
                title: tr!("inspector.panel_page.enclosure"),
                hint: housing.map_or_else(|| tr!("properties.none").to_string(), |h| h.size.clone()),
                props: match housing {
                    Some(h) => vec![
                        read(tr!("cables.list.size"), format!("{} mm", h.size)),
                        read(tr!("devices.structure.layout_page"), h.page.as_ref().map_or_else(|| DASH.to_string(), |(_, n)| n.clone())),
                    ],
                    None => Vec::new(),
                },
                note: housing.is_none().then_some(tr!("devices.structure.no_enclosure_panels_panels_gives_this")),
                ..Section::default()
            });
        }
        // What has it: the devices by tag, from the Devices table's rows.
        let mut tags: Vec<String> = ecad_widgets::table::TableSource::keys(&self.panel.devices.source)
            .iter()
            .filter_map(|k| self.panel.devices.source.row(*k))
            .filter(|d| match a {
                Aspect::Location => d.location.split_whitespace().next() == Some(r.designation.as_str()),
                Aspect::Function => d.entry.properties.get(5).cloned().flatten().is_some_and(|f| f == r.designation),
            })
            .filter_map(|d| d.entry.shown())
            .collect();
        tags.sort_by(|x, y| ecad_widgets::table::natural_cmp(x, y));
        sections.push(Section {
            title: tr!("terminal_strips.strips.holds"),
            hint: devices.clone(),
            lines: tags.into_iter().map(|t| (t, String::new())).collect(),
            props: vec![
                read(en!("developer.debugger.pages"), r.pages.to_string()),
                read(en!("devices.structure.location_boxes"), r.boxes.to_string()),
            ],
            ..Section::default()
        });
        let about = v.picked_id().map(|id| match a {
            Aspect::Location => About::Location(id.into()),
            Aspect::Function => About::Function(id.into()),
        });
        Some(Detail {
            about: about.into_iter().collect(),
            group: true,
            title: r.designation.clone(),
            subtitle: kind_line(kind, &[r.description.as_deref().unwrap_or(""), &devices]),
            go: housing
                .and_then(|h| h.page.as_ref())
                .map(|(pg, _)| (tr!("reports.detail.layout").to_string(), Go::Place(*pg, ecad_model::Pt::default()))),
            sections,
            ..Detail::default()
        })
    }
}

/// What a list asks of the app once it is drawn.
enum Todo {
    Change(Aspect, Change),
    Run(StructureRun),
    Page(ecad_model::PageId),
}

/// Each location's enclosure, by the location's id. `numbers`: each page's number.
fn housing(doc: &ecad_model::Document, numbers: &HashMap<ecad_model::PageId, &str>) -> HashMap<EntryId, Housing> {
    use ecad_electrical::panel;
    let n = |v: ecad_model::geometry::units::Mm| ecad_model::geometry::units::number_text(v.0, "");
    panel::enclosures(doc)
        .filter_map(|(e, enc)| {
            let page = panel::page_of(doc, e).map(|pg| (pg, numbers.get(&pg).map(|n| (*n).to_string()).unwrap_or_default()));
            let size = format!("{} \u{d7} {} \u{d7} {}", n(enc.size.width), n(enc.size.height), n(enc.size.depth));
            Some((ecad_model::hex_id(&enc.location.hex())?, Housing { size, page }))
        })
        .collect()
}

/// Small words over a list.
fn words(ui: &mut egui::Ui, text: &str, ink: ecad_model::palette::Color) {
    ui.label(egui::RichText::new(text).font(crate::shell::bar::font(ui, ui_type::SMALL)).color(ecad_widgets::color(ink)));
}

/// One list's panel: its title, its search, what is being asked over it, then its rows.
fn panel(ui: &mut egui::Ui, v: &mut StructureView, a: Aspect, todo: &mut Vec<Todo>) {
    let i = at(a);
    let inside = Stack::inside(ui);
    let room = (ui.available_height() - 2.0 * (space::M + ecad_widgets::tokens::line::HAIRLINE_PX)).max(0.0);
    let shown = Stack::frame().show(ui, |ui| {
        ui.set_width(inside);
        ui.set_min_height(room);
        let n = v.lists[i].rows.len() as u64;
        let (title, count) = match a {
            Aspect::Location => (tr!("reports.headers.locations"), tr!("devices.structure.n_location", n = n)),
            Aspect::Function => (tr!("devices.structure.functions"), tr!("devices.structure.n_function", n = n)),
        };
        let unused = v.lists[i].rows.iter().filter(|r| r.unused).count();
        let summary = if unused > 0 { format!("{count} \u{b7} {unused} {}", tr!("cables.list.not_used_2")) } else { count };
        if !v.stacks[i].head(ui, 0, title, "", &summary) {
            return;
        }
        v.tables[i].search_field(ui, 220.0);
        ui.add_space(space::S);
        asked(ui, v, a, todo);
        if v.focus == i {
            if let Some(e) = &v.error {
                ecad_widgets::live::announce_new(ui.ctx(), "ecad.structure", e);
                words(ui, e, ecad_widgets::SHELL.error);
                ui.add_space(space::S);
            }
            if let Some(note) = &v.note {
                words(ui, note, ecad_widgets::SHELL.text_2);
                ui.add_space(space::S);
            }
        }
        let h = ui.available_height().max(4.0 * ecad_widgets::tokens::size::ROW_TABLE);
        ui.allocate_ui(egui::vec2(inside, h), |ui| {
            ui.set_min_height(h);
            rows(ui, v, a, todo);
        });
    });
    // A click anywhere in the panel makes it the one the ribbon acts on.
    if ui.input(|i| i.pointer.any_pressed()) && ui.rect_contains_pointer(shown.response.rect) {
        v.focus = i;
    }
}

/// The table of `a`'s list, and what a person did in it.
fn rows(ui: &mut egui::Ui, v: &mut StructureView, a: Aspect, todo: &mut Vec<Todo>) {
    let i = at(a);
    let searching = !v.tables[i].query.trim().is_empty();
    if v.lists[i].search(searching) {
        v.laid_out(i);
    }
    for e in v.tables[i].show(ui, &v.lists[i]) {
        if v.lists[i].asks_checks(&e) {
            continue;
        }
        match e {
            TableEvent::Selected(_) => v.focus = i,
            TableEvent::Commit { key, col, value } => {
                v.focus = i;
                let Some(r) = v.lists[i].row(key) else { continue };
                let typed = value.trim().to_string();
                let edit = edit(a, &r.key);
                if col == TAG && !typed.is_empty() && typed != r.tag && typed != r.designation {
                    todo.push(Todo::Change(a, Change::Edit(EditParams { tag: Some(typed), ..edit })));
                } else if col == DESCRIPTION && typed != r.description.clone().unwrap_or_default() {
                    let description = Some(Some(typed).filter(|d| !d.is_empty()));
                    todo.push(Todo::Change(a, Change::Edit(EditParams { description, ..edit })));
                } else if let Some(n) = crate::reports::report::user_field(col).filter(|n| typed != list::user_text(r, *n)) {
                    let user = Some([(n.word().to_string(), Some(typed).filter(|v| !v.is_empty()))].into());
                    todo.push(Todo::Change(a, Change::Edit(EditParams { user, ..edit })));
                }
            }
            TableEvent::GoTo { key, .. } | TableEvent::Open(key) => {
                todo.extend(v.lists[i].housing.get(&key).and_then(|h| h.page.as_ref()).map(|p| Todo::Page(p.0)));
            }
            TableEvent::Button { key, .. } => v.fold(i, key),
            TableEvent::Export(what) => crate::workspace::export(ui, what),
        }
    }
    if let Some((id, onto)) = v.tables[i].take_dropped() {
        v.focus = i;
        let of = |id: EntryId| v.lists[i].row(id).map(|r| r.key.clone());
        todo.extend(of(id).map(|entry| Todo::Change(a, Change::Move { entry, under: onto.and_then(of) })));
    }
    if let Some((id, item)) = v.tables[i].take_menu() {
        v.focus = i;
        v.tables[i].selection.click(id);
        todo.extend(list::MENU.get(item).map(|run| Todo::Run(*run)));
    }
}

/// The stable id of the box an entry's place is picked in.
const PLACE: &str = "ecad.structure.place";

/// The box an entry's place is picked in, no wider than a designation needs.
fn place_of(ui: &mut egui::Ui, a: Aspect, others: &[Entry], current: &str, b: TreeBox<'_>) -> TreePicked {
    ui.scope(|ui| {
        ui.set_max_width(320.0);
        tree_select(ui, a, others, current, b)
    })
    .inner
}

/// What is being asked over `a`'s list: a new tag to type, an entry to pick, or whether a branch goes.
fn asked(ui: &mut egui::Ui, v: &mut StructureView, a: Aspect, todo: &mut Vec<Todo>) {
    let i = at(a);
    let Some((_, asking)) = v.asking.as_mut().filter(|(x, _)| *x == a) else { return };
    let list = &v.lists[i];
    let name = |id: EntryId| list.row(id).map(|r| r.designation.clone()).unwrap_or_default();
    let key = |id: EntryId| list.row(id).map(|r| r.key.clone());
    // Over: with a change to run, or with none.
    let mut over: Option<Option<Change>> = None;
    ui.horizontal(|ui| {
        ui.set_min_height(ecad_widgets::tokens::size::CONTROL);
        match asking {
            Asking::Add { under, tag } => {
                let say = match under {
                    Some(id) => tr!("devices.structure.new_tag_under_name", name = name(*id)),
                    None => tr!("devices.structure.new_tag_then_enter").to_string(),
                };
                let r = ecad_widgets::control::TextEntry::new(tag, &say)
                    .author_id("ecad.structure.entry")
                    .placeholder(ecad_electrical::locations::designations::example(a))
                    .width(140.0)
                    .show(ui);
                // A dialog keeps the keyboard until the frame after it closed.
                if ui.memory(|m| m.top_modal_layer().is_some()) {
                    ui.ctx().request_repaint();
                } else if std::mem::take(&mut v.focus_entry) {
                    r.request_focus();
                }
                words(ui, &say, ecad_widgets::SHELL.text_3);
                if r.lost_focus() {
                    let typed = tag.trim().to_string();
                    let entered = ui.input(|i| i.key_pressed(egui::Key::Enter)) && !typed.is_empty();
                    over =
                        Some(entered.then(|| {
                            Change::Add(AddParams { aspect: a, tag: typed, parent: under.and_then(key), description: None, language: None })
                        }));
                }
            }
            Asking::MoveTo { entry, opening } => {
                let from = list.row(*entry).map(|r| r.designation.clone()).unwrap_or_default();
                let parent = list.row(*entry).and_then(|r| r.parent.as_deref()).and_then(ecad_model::hex_id).map(name);
                let top = tr!("devices.structure.top_level");
                let say = tr!("devices.structure.move_name_to", name = from);
                let now = parent.unwrap_or_default();
                words(ui, &say, ecad_widgets::SHELL.text_2);
                let shown = if now.is_empty() { top } else { &now };
                let others = list.others(a, *entry);
                let place = TreeBox { shown, label: &say, name: PLACE, none: Some(top), add: false, open: *opening };
                let picked = place_of(ui, a, &others, &now, place);
                let to = picked.value.filter(|p| *p != now);
                if let Some(to) = to {
                    let under = others.iter().find(|e| e.designation == to).map(|e| e.key.clone());
                    over = Some(key(*entry).map(|entry| Change::Move { entry, under }));
                } else if !picked.open && !std::mem::take(opening) {
                    over = Some(None);
                }
                *opening = false;
            }
            Asking::MergeInto { entry, opening } => {
                let say = tr!("devices.structure.merge_name_into", name = name(*entry));
                words(ui, &say, ecad_widgets::SHELL.text_2);
                let others = list.others(a, *entry);
                let place = TreeBox { shown: DASH, label: &say, name: PLACE, none: None, add: false, open: *opening };
                let picked = place_of(ui, a, &others, "", place);
                if let Some(into) = picked.value.and_then(|p| others.iter().find(|e| e.designation == p)) {
                    over = Some(key(*entry).map(|entry| Change::Merge { entry, into: into.key.clone() }));
                } else if !picked.open && !*opening {
                    over = Some(None);
                }
                *opening = false;
            }
            Asking::Remove { entry, opening } => {
                let under = list.index(*entry).map_or(0, |i| list.branch(i).len().saturating_sub(1));
                ui.label(
                    egui::RichText::new(tr!("devices.structure.remove_with_n_under", n = under as u64, name = name(*entry)))
                        .color(ecad_widgets::color(ecad_widgets::SHELL.text)),
                );
                let yes = ui.add(Button::new(tr!("cables.editor.remove")).kind(Kind::Danger).small());
                ecad_widgets::prim::author_id(&yes, "ecad.structure.remove");
                if std::mem::take(opening) {
                    yes.request_focus();
                }
                let no = ui.add(Button::new(tr!("agent.undo_session.cancel")).small());
                if yes.clicked() {
                    over = Some(key(*entry).map(|entry| Change::Remove { entry, with_all: true }));
                } else if no.clicked() || crate::shell::keys::take_escape(ui.ctx()) {
                    over = Some(None);
                }
            }
        }
    });
    ui.add_space(space::S);
    if let Some(change) = over {
        v.asking = None;
        todo.extend(change.map(|c| Todo::Change(a, c)));
        // The list has the keyboard again.
        ui.memory_mut(|m| m.request_focus(v.tables[i].id()));
    }
}
