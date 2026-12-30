//! A check as a card, as the Checks card lists the checks about what is selected: its mark, what was found
//! and where (a click goes to it), its fix buttons (the first primary) and the way to its
//! page. The project's checks are the Checks screen (Release ▸ Checks).

use ecad_electrical::checks::{About, Object, Severity};
use ecad_electrical::properties::Target;
use ecad_text_macros::tr;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Sense, pos2};

use crate::checks::panel::{ChecksPanel, Row};
use crate::inspector::widgets as w;
use crate::pages::project_panel::Action;
use crate::shell::app::App;

/// The column with a check's mark, left of its text.
const MARK_COLUMN: f32 = 26.0;

/// The card's sentence: what, which and where.
pub(crate) fn sentence(r: &Row) -> String {
    let what = crate::checks::what(&r.check);
    // A sentence of its own (`what` or `which`) loses its full stop, so the card ends with one.
    let mut s = what.trim_end_matches('.').to_string();
    let which = crate::checks::which(&r.check);
    let which = which.trim_end_matches('.');
    if !which.is_empty() && !what.contains(which) {
        s.push_str(": ");
        s.push_str(which);
    }
    if !r.locator.is_empty() {
        s.push_str(", ");
        s.push_str(&r.locator);
    }
    s.push('.');
    s
}

/// One check as a card: its mark, its sentence (a click goes to it), its fix buttons (the first
/// primary) and, where it is on a page, Go to its page. It is spoken as `label`.
pub(crate) fn card(ui: &mut egui::Ui, r: &Row, label: &str, writable: bool, out: &mut Vec<Action>) {
    let width = ui.available_width();
    ui.add_space(space::M);
    let top = ui.cursor().top();
    w::severity_mark(ui.painter(), pos2(ui.cursor().left() + 8.0, top + 9.0), r.check.severity());
    let text_w = width - MARK_COLUMN;
    let resp = ui
        .horizontal(|ui| {
            ui.add_space(MARK_COLUMN);
            ui.vertical(|ui| {
                ui.set_max_width(text_w);
                ui.add(egui::Label::new(w::rich(ui, sentence(r), ui_type::BODY, w::text())).wrap().sense(Sense::click()))
            })
            .inner
        })
        .inner;
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if resp.on_hover_text(tr!("inspector.checks_tab.show_it_on_the_page")).clicked() {
        out.push(Action::OpenCheck(Box::new(r.check.clone())));
    }
    ui.add_space(space::S);
    // Wrapped, so long fix names go to a next line instead of past the panel's edge.
    ui.horizontal_wrapped(|ui| {
        ui.add_space(MARK_COLUMN);
        if let Some(f) = r.check.fix {
            for (k, name) in crate::checks::list::fix_names(f).into_iter().enumerate() {
                let why = (!writable).then_some(tr!("inspector.checks_tab.the_project_is_read_only"));
                if w::button(ui, &name, k == 0, why).clicked()
                    && let Some(a) = ChecksPanel::fix(r, f, k)
                {
                    out.push(a);
                }
            }
        }
        if r.check.page.is_some() && w::button(ui, tr!("cables.list.go_to_its_page"), false, None).clicked() {
            out.push(Action::OpenCheck(Box::new(r.check.clone())));
        }
    });
    ui.add_space(space::S);
}

/// `1 error`, `2 warnings`, `4 notes`: how many checks of severity `s` there are.
pub(crate) fn severity_count(s: Severity, n: usize) -> String {
    let n = n as u64;
    match s {
        Severity::Error => tr!("checks.count.errors", n = n),
        Severity::Warning => tr!("checks.count.warnings", n = n),
        Severity::Note => tr!("checks.count.notes", n = n),
    }
}

/// `1 error · 1 warning`.
pub(crate) fn count_words(errors: usize, warnings: usize) -> String {
    format!("{} \u{b7} {}", severity_count(Severity::Error, errors), severity_count(Severity::Warning, warnings))
}

/// `rows` as a panel lists them: each by itself, but the notes of one kind together (they follow each other in book order).
pub(crate) fn by_notes(rows: &[Row]) -> impl Iterator<Item = &[Row]> {
    rows.chunk_by(|a, b| a.check.severity() == Severity::Note && b.check.severity() == Severity::Note && a.check.kind == b.check.kind)
}

/// The row that opens and closes `notes`, all of one kind, with how many there are; whether they are open. One alone has no
/// such row and is always open. What was opened is remembered while the project ([`crate::shell::app::Seen`]) is open.
pub(crate) fn notes_open(ui: &mut egui::Ui, project: u64, notes: &[Row]) -> bool {
    let [first, _, ..] = notes else { return true };
    let kind = first.check.kind;
    let id = egui::Id::unique(("ecad.checks.notes", project, kind.name()));
    let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let (title, count) = (crate::checks::kind_words(kind), severity_count(Severity::Note, notes.len()));
    let r = ecad_widgets::panel::section_header_with(ui, open, &title, &count, space::M).on_hover_text(&title);
    let said = format!("{title} \u{b7} {count}");
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, &said));
    if r.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_temp(id, open));
    }
    open
}

/// How many cards a group shows; the rest are counted, and listed in the Checks screen.
const SHOWN: usize = 50;

/// What Checks has on the page shown and on what is selected on it.
#[derive(Debug, Default)]
pub(crate) struct OnSelection {
    reading: bool,
    /// The project it is of.
    project: u64,
    /// The open page's rows; with something selected, those about the page itself.
    page: Vec<Row>,
    /// How many more rows are on other things on the page.
    elsewhere: usize,
    /// A selected wire, line, cable or arrow, or several objects.
    objects: Option<Vec<Row>>,
    /// The selected device, less what is listed at its symbol.
    device: Option<(String, Vec<Row>)>,
    symbol: Vec<Row>,
}

impl OnSelection {
    pub(crate) fn of(t: &mut App) -> OnSelection {
        let page = t.panel.active;
        let device = t.settings.inspector.device.as_ref();
        let device = device.and_then(|d| Some((d.component?, d.tag.clone(), d.on_symbol.clone())));
        let objects: Vec<About> = match (&device, t.props.lock()) {
            (None, Ok(sh)) => sh.view.sections.iter().filter_map(|s| s.target.as_ref()).flat_map(abouts).collect(),
            _ => Vec::new(),
        };
        let on_page = t.checks_on(&page.map(About::Page).into_iter().collect::<Vec<_>>());
        let mut out = OnSelection { reading: on_page.reading, project: t.seen.project_serial, ..OnSelection::default() };
        if device.is_none() && objects.is_empty() {
            out.page = on_page.rows.to_vec();
            return out;
        }
        if let Some((c, tag, on_symbol)) = device {
            let rows = t.checks_on(&[About::Device(c)]).rows.to_vec();
            let (symbol, rest) = rows.into_iter().partition(|r| matches!(r.check.object, Object::ConnectionPoint(p) if on_symbol.contains(&p)));
            (out.symbol, out.device) = (symbol, Some((tag, rest)));
        } else {
            out.objects = Some(t.checks_on(&objects).rows.to_vec());
        }
        let listed: Vec<&Row> = out.objects.iter().flatten().chain(out.device.iter().flat_map(|d| &d.1)).chain(&out.symbol).collect();
        let rest: Vec<&Row> = on_page.rows.iter().filter(|r| !listed.contains(r)).collect();
        // A rail, a trunking run or the enclosure of a layout page has no level of its own here: what is found on one is the page's.
        let of_page = |o| matches!(o, Object::None | Object::PanelItem(_) | Object::Enclosure(_));
        let own: Vec<Row> = rest.iter().filter(|r| of_page(r.check.object)).map(|r| (*r).clone()).collect();
        (out.elsewhere, out.page) = (rest.len() - own.len(), own);
        out
    }
}

/// What a section of Properties is about, as Checks knows it; the page has its own group.
fn abouts(target: &Target) -> Vec<About> {
    match target {
        Target::Page(_) | Target::Project => Vec::new(),
        Target::Devices(ds) => ds.iter().copied().map(About::Device).collect(),
        Target::Aids(xs) => xs.iter().copied().map(About::Aid).collect(),
        Target::Wire(w) => vec![About::Wire(*w)],
        Target::Line(r) => vec![About::Route(*r)],
        Target::Cable(k) => vec![About::Cable(*k)],
        Target::Reference(r) => vec![About::Symbol(*r)],
    }
}

/// The Checks card: the open page's checks, or with something selected the page's own and those about what is selected:
/// Device (the device's, or one of its connection points not on the selected symbol) and Symbol (a connection point drawn on
/// the selected symbol), or the wire, line or cable. Each finding is there once. The project's checks are the Checks screen
/// (Release ▸ Checks).
pub(crate) fn selection(ui: &mut egui::Ui, cx: &mut crate::inspector::Cx<'_>, on: &OnSelection) {
    use crate::inspector::{LEVEL_DEVICE, LEVEL_OBJECTS, LEVEL_PAGE, LEVEL_SYMBOL};
    if on.reading {
        ui.add_space(space::S);
        ui.label(w::rich(ui, tr!("plc.detail.checks_being_read"), ui_type::SMALL, w::text_3()));
        return;
    }
    let of_page = tr!("inspector.levels.checks_on_this_page");
    // Nothing on the page itself is not "no checks on this page" while something drawn on it has one.
    let more = (on.elsewhere > 0).then(|| tr!("inspector.levels.elsewhere_on_this_page", n = on.elsewhere as u64));
    if !on.page.is_empty() || more.is_none() {
        list(ui, cx, on.project, LEVEL_PAGE, &on.page, of_page, tr!("inspector.levels.no_checks_on_this_page"));
    }
    if let Some(words) = more {
        ui.add_space(space::S);
        let r = ui.label(w::rich(ui, words, ui_type::SMALL, w::text_3()));
        ecad_widgets::prim::author_id(&r, "ecad.inspector.checks.elsewhere");
    }
    if let Some(rows) = &on.objects {
        list(ui, cx, on.project, LEVEL_OBJECTS, rows, tr!("inspector.levels.checks_on_selection"), tr!("inspector.levels.no_checks_on_selection"));
    }
    let Some((tag, rows)) = &on.device else { return };
    let title = tr!("inspector.device.checks_on_tag", tag = tag.clone());
    list(ui, cx, on.project, LEVEL_DEVICE, rows, &title, &tr!("inspector.device.no_checks_on_tag", tag = tag.clone()));
    let (title, none) = (tr!("inspector.levels.checks_on_this_symbol"), tr!("inspector.levels.no_checks_on_this_symbol"));
    list(ui, cx, on.project, LEVEL_SYMBOL, &on.symbol, title, none);
}

/// The checks about the device picked in a list, a section at the foot of its panel.
pub(crate) fn device_section(ui: &mut egui::Ui, cx: &mut crate::inspector::Cx<'_>, on: &OnSelection) {
    let Some((tag, rows)) = &on.device else { return };
    let mut folded = std::mem::take(&mut cx.insp.folded);
    let count = if on.reading { String::new() } else { rows.len().to_string() };
    w::section(ui, &mut folded, cx.full, "checks", tr!("cables.list.checks"), &count, false, |ui| {
        if on.reading {
            ui.label(w::rich(ui, tr!("plc.detail.checks_being_read"), ui_type::SMALL, w::text_3()));
            return;
        }
        let title = tr!("inspector.device.checks_on_tag", tag = tag.clone());
        let none = tr!("inspector.device.no_checks_on_tag", tag = tag.clone());
        list(ui, cx, on.project, crate::inspector::LEVEL_DEVICE, rows, &title, &none);
    });
    cx.insp.folded = folded;
}

/// A group's checks: a card each, or a row that opens for the notes of one kind, under `title` (its stable id `ecad.inspector.checks.<level>`), or one grey line `none` when
/// there are none.
fn list(ui: &mut egui::Ui, cx: &mut crate::inspector::Cx<'_>, project: u64, level: &str, rows: &[Row], title: &str, none: &str) {
    ui.add_space(space::S);
    if rows.is_empty() {
        ui.label(w::rich(ui, none, ui_type::SMALL, w::text_3()));
        return;
    }
    let head = ui.label(w::rich(ui, title, ui_type::SMALL, w::text_3()));
    ecad_widgets::prim::author_id(&head, &format!("ecad.inspector.checks.{level}"));
    let (mut room, mut left_out) = (SHOWN, 0);
    for together in by_notes(rows) {
        if !notes_open(ui, project, together) {
            continue;
        }
        let shown = together.len().min(room);
        for r in together.iter().take(shown) {
            card(ui, r, &crate::checks::panel::row_label(r), cx.fixes, &mut cx.panel_out);
        }
        room -= shown;
        left_out += together.len() - shown;
    }
    if let Some(n) = Some(left_out).filter(|n| *n > 0) {
        ui.label(w::rich(ui, tr!("inspector.levels.more_in_checks", n = n as u64), ui_type::SMALL, w::text_3()));
    }
}
