//! Properties of a report page: what the page's report shows (its place, filter, sort, group and columns), in words, and the
//! fields that change it. Each change is one `report {page, …}` and one step to undo. The list the page was made from is the
//! person's own and stays as it is.

use ecad_electrical::reports::commands::report::{PlaceParam, ReportParams};
use ecad_electrical::reports::kept::{ReportModels, filter_words};
use ecad_model::objects::report::{
    self, Choices, ColumnWord, FilterLine, FilterValue, Form, GroupLine, ListColumn, Lists, MAX_SORT, Place, ReportColumn, ReportHeading, RollUp,
    SortLine, Test,
};
use ecad_model::{Document, PageId, Word};
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::prim::{self, Kind, Tone};
use ecad_widgets::tokens::space;
use eframe::egui;

use super::report::Names;
use super::to_page::{Aspect, ColumnNames, in_words, places};
use crate::inspector::widgets;
use crate::shell::table_editor::{Caps, Row, TableEditor};

/// The section of the Page card these fields are in.
pub(crate) const SECTION: &str = "page.report";

/// Stable ids (author ids); a field of the filter's or the sort's line `n` ends in `.n`.
pub const PLACE: &str = "ecad.page.report.place";
pub const FILTER_COLUMN: &str = "ecad.page.report.filter.column";
pub const FILTER_TEST: &str = "ecad.page.report.filter.test";
pub const FILTER_VALUE: &str = "ecad.page.report.filter.value";
pub const FILTER_ADD: &str = "ecad.page.report.filter.add";
pub const FILTER_REMOVE: &str = "ecad.page.report.filter.remove";
pub const SORT: &str = "ecad.page.report.sort";
pub const REVERSED: &str = "ecad.page.report.reversed";
pub const GROUP: &str = "ecad.page.report.group";
pub const NEW_SHEET: &str = "ecad.page.report.new_sheet";
pub const COLUMNS: &str = "ecad.page.report.columns";
pub const TOO_MANY: &str = "ecad.page.report.too_many";
pub const ROLL_UP: &str = "ecad.page.report.roll_up";
pub const FORM: &str = "ecad.page.report.form";
pub const JOIN: &str = "ecad.page.report.join";
pub const JOINED: &str = "ecad.page.report.joined";

/// What the table editor of the columns edits.
pub(crate) const EDITS_COLUMNS: &str = "report_columns";

/// What a report page shows, copied from the project.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportView {
    pub choices: Choices<ColumnWord>,
    /// The places to choose from, and which it is of; none when its location is gone.
    pub places: Vec<(PlaceParam, String)>,
    pub place: Option<usize>,
    /// The columns of the list it is of.
    pub names: ColumnNames,
    /// The level its locations are rolled up to, and those to choose from.
    pub roll_up: RollUp,
    pub levels: Vec<(RollUp, String)>,
    pub form: Form,
    /// Whether rows that say the same are one line; `None` where that is not offered: a parts list with no two alike.
    pub join: Option<bool>,
    /// How many rows were joined into how many lines, while they are.
    pub joined: Option<(usize, usize)>,
    /// The columns to untick for the others to have the width they need; empty while they all have it.
    pub too_many: Vec<usize>,
}

/// The filter line being typed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Typed {
    /// 0: any column; then each column.
    column: usize,
    test: usize,
    value: String,
}

/// The columns of the list `c` is chosen on, those it uses among them.
fn of<C: ListColumn + ecad_electrical::reports::ReportColumn>(c: &Choices<C>, names: &Names) -> ColumnNames {
    let shown = c.columns.iter().map(|c| c.field);
    let judged = c.filter.iter().filter_map(|l| l.field).chain(c.sort.iter().map(|s| s.field)).chain(c.group.iter().map(|g| g.field));
    ColumnNames::of(names, &shown.chain(judged).collect::<Vec<C>>())
}

/// What `page` shows, its rows as `reports` have them; `between`: there are wires between cabinets to list.
pub fn read(doc: &Document, page: PageId, reports: Option<&ReportModels>, between: bool) -> Option<ReportView> {
    let id = doc.pages().get(&page)?.kind.report()?;
    let r = report::report(doc, id)?;
    let names: &Names = &reports.map(|o| o.field_names().clone()).unwrap_or_default();
    let names = match &r.lists {
        Lists::Wires(c) => of(c, names),
        Lists::Cables(c) => of(c, names),
        Lists::CableTypes(c) => of(c, names),
        Lists::WireTypes(c) => of(c, names),
        Lists::Fuses(c) => of(c, names),
        Lists::Parts(c) => of(c, names),
        Lists::ConnectorPins(c) => of(c, names),
        Lists::Devices(c) => of(c, names),
        Lists::Terminals(c) => of(c, names),
        Lists::PlcChannels(c) => of(c, names),
    };
    // Only a wire list can be of the wires between cabinets.
    let places = places(doc, r.place == Place::BetweenCabinets || between && matches!(r.lists, Lists::Wires(_)));
    let of = match r.place {
        Place::Project => PlaceParam::Project,
        Place::Location(l) => PlaceParam::Location(l.hex()),
        Place::BetweenCabinets => PlaceParam::BetweenCabinets,
    };
    let place = places.iter().position(|(p, _)| *p == of);
    let levels = super::bom_setup::roll_up(&super::bom_setup::location_levels(doc), r.roll_up);
    let too_many = ecad_electrical::pages::generated::too_many_columns(doc, page);
    // A parts list adds its parts up already, so it is worked out whether two of its rows are alike.
    let into = if r.join || matches!(r.lists, Lists::Parts(_)) { reports.and_then(|o| o.joins_into(doc, id)) } else { None };
    let offered = r.join || !matches!(r.lists, Lists::Parts(_)) || into.is_some_and(|(rows, lines)| lines < rows);
    let (join, joined) = (offered.then_some(r.join), into.filter(|_| r.join));
    Some(ReportView { too_many, choices: r.lists.words(), places, place, names, roll_up: r.roll_up, levels, form: r.form, join, joined })
}

/// The tests a filter line offers, in order: those that compare with a value first.
/// `None`: one that compares, with no value to compare with.
fn test(n: usize, value: Option<FilterValue>) -> Option<Test> {
    match n {
        0 => value.map(Test::Contains),
        1 => value.map(Test::Is),
        2 => value.map(Test::IsNot),
        3 => Some(Test::IsBlank),
        _ => Some(Test::IsNotBlank),
    }
}

/// How many of [`test`]'s compare with a value.
const WITH_VALUE: usize = 3;

/// Bring field `r` into view with the keyboard on it.
fn arrive(r: &egui::Response) {
    r.scroll_to_me(Some(egui::Align::Center));
    r.request_focus();
}

/// The section's fields; `go_to` is the line to bring into view. Returns the change asked for, and whether the columns are to be edited.
pub(crate) fn show(ui: &mut egui::Ui, v: &ReportView, typed: &mut Typed, go_to: Option<Aspect>, writable: bool) -> (Option<ReportParams>, bool) {
    let mut out = None;
    let mut edit = false;
    let columns = v.names.offered();
    // A list to pick a column from, after `first` for none.
    let with = |first: &'static str| -> Vec<&str> { std::iter::once(first).chain(columns.iter().map(|(_, name)| name.as_str())).collect() };
    let at = |c: Option<&ColumnWord>| c.and_then(|c| columns.iter().position(|(x, _)| x == c)).map_or(0, |n| n + 1);
    let column = |n: usize| n.checked_sub(1).and_then(|n| columns.get(n)).map(|(c, _)| c.clone());
    let changed = |c: Choices<ColumnWord>, a: Aspect| Some(super::to_page::params(&[a], c));

    widgets::row(ui, tr!("inspector.layout_tab.where"), |ui| {
        let words: Vec<&str> = v.places.iter().map(|(_, w)| w.as_str()).collect();
        let mut n = v.place.unwrap_or(usize::MAX);
        let width = ui.available_width();
        let gone = tr!("printed.location_gone");
        if Select::new(&mut n, &words, tr!("inspector.layout_tab.where"))
            .author_id(PLACE)
            .placeholder(gone)
            .read_only(!writable)
            .width(width)
            .show(ui)
            .changed()
        {
            out = v.places.get(n).map(|(p, _)| ReportParams { place: Some(p.clone()), ..Default::default() });
        }
    });
    for (n, l) in v.choices.filter.iter().enumerate() {
        widgets::row(ui, if n == 0 { tr!("workspace.frame.filter") } else { "" }, |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if writable {
                    let x = ui.add(prim::Button::new("\u{d7}").kind(Kind::Quiet).small()).on_hover_text(tr!("cables.editor.remove"));
                    prim::author_id(&x, &format!("{FILTER_REMOVE}.{n}"));
                    if x.clicked() {
                        let mut c = v.choices.clone();
                        c.filter.remove(n);
                        out = changed(c, Aspect::Filter);
                    }
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let words = crate::text::said(&filter_words(l, |c| v.names.name(c)));
                    ui.add(egui::Label::new(widgets::rich(ui, words, ecad_widgets::tokens::ui_type::BODY, widgets::text())).truncate());
                });
            });
        });
    }
    if writable && let Some(l) = new_line(ui, v, typed, &with(tr!("printed.any_column")), column, go_to == Some(Aspect::Filter)) {
        let mut c = v.choices.clone();
        c.filter.push(l);
        out = changed(c, Aspect::Filter);
    }
    for n in 0..(v.choices.sort.len() + 1).min(MAX_SORT) {
        let now = v.choices.sort.get(n);
        if now.is_none() && !writable {
            continue;
        }
        let label = if n == 0 { tr!("reports.to_page.sort") } else { tr!("reports.report_choices.then_by") };
        widgets::row(ui, label, |ui| {
            let mut k = at(now.map(|s| &s.field));
            let mut reversed = now.is_some_and(|s| s.descending);
            let width = (ui.available_width() - REVERSED_WIDTH).max(80.0);
            let mut c = v.choices.clone();
            if Select::new(&mut k, &with(tr!("cables.editor.none")), label)
                .author_id(&format!("{SORT}.{n}"))
                .read_only(!writable)
                .width(width)
                .show(ui)
                .changed()
            {
                match (column(k), c.sort.get_mut(n)) {
                    (Some(field), Some(s)) => s.field = field,
                    (Some(field), None) => c.sort.push(SortLine { field, descending: false }),
                    (None, Some(_)) => drop(c.sort.remove(n)),
                    (None, None) => {}
                }
                out = changed(c, Aspect::Sort);
            } else if now.is_some() {
                let r = ui.add_enabled_ui(writable, |ui| prim::Checkbox::new(&mut reversed, tr!("reports.report_choices.reversed")).show(ui)).inner;
                prim::author_id(&r, &format!("{REVERSED}.{n}"));
                if r.changed() {
                    c.sort.iter_mut().skip(n).take(1).for_each(|s| s.descending = reversed);
                    out = changed(c, Aspect::Sort);
                }
            }
        });
    }
    let group = v.choices.group.as_ref();
    widgets::row(ui, tr!("reports.panel.group"), |ui| {
        let mut k = at(group.map(|g| &g.field));
        let width = ui.available_width();
        let r = Select::new(&mut k, &with(tr!("cables.editor.none")), tr!("reports.panel.group"))
            .author_id(GROUP)
            .read_only(!writable)
            .width(width)
            .show(ui);
        if go_to == Some(Aspect::Group) {
            arrive(&r);
        }
        if r.changed() {
            let new_sheet = group.is_some_and(|g| g.new_sheet);
            out = changed(Choices { group: column(k).map(|field| GroupLine { field, new_sheet }), ..v.choices.clone() }, Aspect::Group);
        }
    });
    if let Some(g) = group {
        widgets::row(ui, "", |ui| {
            let mut on = g.new_sheet;
            let r = ui.add_enabled_ui(writable, |ui| prim::Checkbox::new(&mut on, tr!("reports.report_choices.new_sheet")).show(ui)).inner;
            prim::author_id(&r, NEW_SHEET);
            if r.changed() {
                out = changed(Choices { group: Some(GroupLine { field: g.field.clone(), new_sheet: on }), ..v.choices.clone() }, Aspect::Group);
            }
        });
    }
    // One level: nothing to roll up.
    if v.levels.len() > 1 {
        let label = tr!("reports.report_choices.roll_up");
        widgets::row(ui, label, |ui| {
            let words: Vec<&str> = v.levels.iter().map(|(_, w)| w.as_str()).collect();
            let mut n = v.levels.iter().position(|(r, _)| *r == v.roll_up).unwrap_or(0);
            let width = ui.available_width();
            if Select::new(&mut n, &words, label).author_id(ROLL_UP).read_only(!writable).width(width).show(ui).changed() {
                out = v.levels.get(n).map(|(r, _)| ReportParams { roll_up: Some(*r), ..Default::default() });
            }
        });
    }
    let label = tr!("reports.report_choices.form");
    widgets::row(ui, label, |ui| {
        let words = [tr!("reports.report_choices.form_list"), tr!("reports.report_choices.form_ruled")];
        let mut n = Form::ALL.iter().position(|f| *f == v.form).unwrap_or(0);
        let width = ui.available_width();
        if Select::new(&mut n, &words, label).author_id(FORM).read_only(!writable).width(width).show(ui).changed() {
            out = Form::ALL.get(n).map(|f| ReportParams { form: Some(*f), ..Default::default() });
        }
    });
    if let Some(mut on) = v.join {
        widgets::row(ui, tr!("inspector.layout_tab.rows"), |ui| {
            let r = ui.add_enabled_ui(writable, |ui| prim::Checkbox::new(&mut on, tr!("reports.report_choices.join")).show(ui)).inner;
            prim::author_id(&r, JOIN);
            if r.changed() {
                out = Some(ReportParams { join: Some(on), ..Default::default() });
            }
        });
    }
    if let Some((n, lines)) = v.joined {
        let words =
            if lines < n { tr!("reports.report_choices.joined_into", n = n, lines = lines) } else { tr!("reports.report_choices.none_alike", n = n) };
        widgets::row(ui, "", |ui| prim::author_id(&prim::body(ui, &words, true), JOINED));
    }
    widgets::row(ui, tr!("reports.detail.columns"), |ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if writable {
                let b = ui.add(prim::Button::new(tr!("inspector.page.edit")).small());
                prim::author_id(&b, COLUMNS);
                edit = b.clicked();
                if go_to == Some(Aspect::Columns) {
                    arrive(&b);
                }
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let words = in_words(Aspect::Columns, &v.choices, &v.names);
                let l = ui.add(egui::Label::new(widgets::rich(ui, &words, ecad_widgets::tokens::ui_type::BODY, widgets::text_2())).truncate());
                l.on_hover_text(words);
            });
        });
    });
    if let Some(words) = too_many(v) {
        let r = prim::note(ui, &words, Tone::Warning);
        prim::author_id(&r, TOO_MANY);
    }
    (out, edit)
}

/// What the page says when its columns need more width than it has, and which to untick.
fn too_many(v: &ReportView) -> Option<String> {
    let name = |i: &usize| v.choices.columns.get(*i).map(|c| v.names.name(Some(&c.field)));
    let names: Vec<String> = v.too_many.iter().filter_map(name).collect();
    (!names.is_empty()).then(|| tr!("reports.report_choices.too_many_columns", columns = names.join(", ")))
}

/// The room a sort line leaves for its Reversed tick.
const REVERSED_WIDTH: f32 = 92.0;

/// The fields a new filter line is typed in, and the line once it is added.
fn new_line(
    ui: &mut egui::Ui, v: &ReportView, typed: &mut Typed, columns: &[&str], column: impl Fn(usize) -> Option<ColumnWord>, go_to: bool,
) -> Option<FilterLine<ColumnWord>> {
    let tests = [
        tr!("reports.report_choices.contains"),
        tr!("reports.report_choices.is"),
        tr!("reports.report_choices.is_not"),
        tr!("reports.report_choices.is_blank"),
        tr!("reports.report_choices.is_not_blank"),
    ];
    let label = if v.choices.filter.is_empty() { tr!("workspace.frame.filter") } else { "" };
    widgets::row(ui, label, |ui| {
        let half = (ui.available_width() - space::S) / 2.0;
        let r = Select::new(&mut typed.column, columns, tr!("reports.report_choices.filter_column")).author_id(FILTER_COLUMN).width(half).show(ui);
        if go_to {
            arrive(&r);
        }
        Select::new(&mut typed.test, &tests, tr!("reports.report_choices.filter_test")).author_id(FILTER_TEST).width(half).show(ui);
    });
    let mut added = false;
    widgets::row(ui, "", |ui| {
        let blank = typed.test < WITH_VALUE && typed.value.trim().is_empty();
        if typed.test < WITH_VALUE {
            let width = (ui.available_width() - REVERSED_WIDTH).max(80.0);
            let r = TextEntry::new(&mut typed.value, tr!("reports.report_choices.filter_value")).author_id(FILTER_VALUE).width(width).show(ui);
            added = !blank && r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        }
        let b = ui.add_enabled(!blank, prim::Button::new(tr!("plc.slot_editor.add")).small());
        prim::author_id(&b, FILTER_ADD);
        added |= b.clicked();
    });
    if !added {
        return None;
    }
    let value = FilterValue::new(&ecad_model::naming::text::clip(typed.value.trim(), 200)).ok();
    let line = FilterLine { field: column(typed.column), test: test(typed.test, value)? };
    typed.value.clear();
    Some(line)
}

/// The editor of a report's columns: those shown, in order, then the others, hidden; the words of a row are its heading.
pub(crate) fn editor(v: &ReportView, writable: bool) -> TableEditor {
    let row = |c: &ColumnWord, heading: Option<String>, shown| {
        let name = v.names.name(Some(c));
        Row { key: c.as_str().into(), text: heading.unwrap_or_else(|| name.clone()), generated: name, shown }
    };
    let on = v.choices.columns.iter().map(|c| row(&c.field, c.heading.as_ref().map(ToString::to_string), true));
    let off = v.names.offered().iter().filter(|(c, _)| v.choices.columns.iter().all(|x| x.field != *c)).map(|(c, _)| row(c, None, false));
    TableEditor::new(EDITS_COLUMNS, tr!("reports.report_choices.columns_of_the_page"), on.chain(off).collect(), Caps::GENERATED, writable)
}

/// The columns the editor's rows say.
///
/// # Errors
/// A heading that is too long; no column shown.
pub(crate) fn columns(v: &ReportView, rows: &[Row]) -> Result<Vec<ReportColumn<ColumnWord>>, crate::AppError> {
    let mut out = Vec::new();
    for r in rows.iter().filter(|r| r.shown) {
        let Some((field, _)) = v.names.offered().iter().find(|(c, _)| c.as_str() == r.key) else { continue };
        let own = Some(r.text.trim()).filter(|t| !t.is_empty() && *t != r.generated);
        let heading = own.map(ReportHeading::new).transpose().map_err(|e| crate::AppError::refused(format!("{}: {e}", r.generated)))?;
        out.push(ReportColumn { field: field.clone(), heading });
    }
    if out.is_empty() { Err(crate::AppError::refused(tr!("reports.report_choices.show_a_column"))) } else { Ok(out) }
}
