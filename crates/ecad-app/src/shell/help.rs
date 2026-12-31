//! Help: the user guides, read inside ECAD. The guides are the files of `docs/user`, built into the program,
//! so what Help shows is the guide of this build and needs nothing else on the computer. Home's **Help** view
//! lists them in groups at the left and shows the picked one at the right; Home's search box filters the list
//! to the guides that hold what is typed, those with it in their title first, then the checks. F1 opens the guide of the workspace shown.
//!
//! The checks are listed too, by their groups: each opens at its own heading. A group has a page of its own, or a
//! table in the Checks guide. A row's **?** on the Checks screen opens the check it is of ([`App::open_help_on`]).
//!
//! # Semantics
//! - The text is shown plainly ([`text`]): headings, paragraphs, lists, tables row by row, bold, `code` and pictures with their
//!   words under them ([`pictures`]).
//! - A link to a guide or a heading opens it here, and **Back** over the text returns to the place it was clicked at. Any other
//!   link opens in the browser ([`links`]).
//! - The guides are in English. In another interface language a line at the top says so.
//! - A check's topic is the heading with the check's own words ([`CheckKind::words`]). One with no topic opens at its
//!   group.
//!
//! Excludes: marking the words found inside a guide.

mod links;
mod pictures;
mod text;

use ecad_model::objects::checks::{CheckGroup, CheckKind};
use ecad_text_macros::tr;
use ecad_widgets::prim;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, text::LayoutJob};

use crate::shell::app::App;
use crate::shell::bar;
use crate::shell::{Tab, Workspace};

use links::Target;

/// The list's width.
const LIST_W: f32 = 240.0;
const ROW_H: f32 = 26.0;
/// The stable id of the button that returns to where a link was clicked.
pub(crate) const BACK: &str = "ecad.help.back";

/// One guide: its group, its title, its file's name and its text.
pub(crate) struct Guide {
    pub(crate) group: &'static str,
    pub(crate) title: &'static str,
    pub(crate) file: &'static str,
    /// Its file, from the repository's root.
    path: &'static str,
    text: &'static str,
}

macro_rules! guide {
    ($group:literal, $title:literal, $file:literal) => {
        guide!($group, $title, $file, concat!("docs/user/", $file, ".md"))
    };
    ($group:literal, $title:literal, $file:literal, $path:expr) => {
        Guide { group: $group, title: $title, file: $file, path: $path, text: include_str!(concat!("../../../../", $path)) }
    };
}

/// The guide that is listed only in a program that was built with what it is about ([`App::has_opc_ua`]).
const OF_OPC_UA: &str = "opc-ua";

/// The group of the pages about checks: the list shows the groups of checks under it, and the checks under theirs.
const CHECKS: &str = "Checks";

/// The page that has the topics of a group of checks, by its file name.
fn page_of(group: CheckGroup) -> usize {
    guide_at(match group {
        CheckGroup::Faults => "checks/wiring",
        CheckGroup::Wires => "checks/nets",
        CheckGroup::Devices => "checks/devices",
        CheckGroup::Parts => "checks/parts",
        CheckGroup::Ratings => "checks/ratings",
        CheckGroup::TerminalStrips => "checks/terminals",
        CheckGroup::Cables => "checks/cables",
        CheckGroup::Plc => "checks/plc",
        CheckGroup::Connectors => "checks/connectors",
        CheckGroup::Pages => "checks/pages",
        CheckGroup::Panel => "checks/panel",
        CheckGroup::Power => "checks/power",
    })
}

/// Every guide, in the order listed.
pub(crate) const GUIDES: &[Guide] = &[
    guide!("Start", "Quick start", "quick-start"),
    guide!("Start", "The workspace", "workspace"),
    guide!("Start", "The panels", "panels"),
    guide!("Start", "Projects", "projects"),
    guide!("Start", "Glossary", "glossary", "docs/reference/glossary.md"),
    guide!("Drawing", "Drawing", "drawing"),
    guide!("Drawing", "Pages", "pages"),
    guide!("Drawing", "Devices", "devices"),
    guide!("Drawing", "Connectors", "connectors"),
    guide!("Drawing", "References", "references"),
    guide!("Drawing", "Locations", "locations"),
    guide!("Drawing", "Properties", "properties"),
    guide!("Drawing", "Styles", "styles"),
    guide!("Drawing", "Images", "images"),
    guide!("Drawing", "A background drawing", "background-drawing"),
    guide!("Data", "Wires", "wires"),
    guide!("Data", "Cables", "cables"),
    guide!("Data", "Terminal strips", "terminal-strips"),
    guide!("Data", "PLC", "plc"),
    guide!("Data", "Circuits", "circuits"),
    guide!("Data", "Simulation", "simulation"),
    guide!("Data", "A PLC over OPC UA", "opc-ua"),
    guide!("Data", "Power and heat", "power"),
    guide!("Data", "Checks", "checks"),
    guide!("Checks", "Wiring that can't work", "checks/wiring"),
    guide!("Checks", "Wires, nets and numbers", "checks/nets"),
    guide!("Checks", "Devices, tags, locations and functions", "checks/devices"),
    guide!("Checks", "Parts and the BOM", "checks/parts"),
    guide!("Checks", "Ratings", "checks/ratings"),
    guide!("Checks", "Terminal strips", "checks/terminals"),
    guide!("Checks", "Cables", "checks/cables"),
    guide!("Checks", "PLC", "checks/plc"),
    guide!("Checks", "Connectors", "checks/connectors"),
    guide!("Checks", "Pages, styles and title blocks", "checks/pages"),
    guide!("Checks", "Panel layout", "checks/panel"),
    guide!("Checks", "Power and heat", "checks/power"),
    guide!("Panels", "Panel layout", "panel-layout"),
    guide!("Panels", "Panel layout in 3D", "panel-3d"),
    guide!("Release", "Publish", "publish"),
    guide!("Release", "Reports", "reports"),
    guide!("Release", "Labels", "labels"),
    guide!("Release", "Releases", "releases"),
    guide!("Project", "Library", "library"),
    guide!("Project", "History", "history"),
    guide!("Project", "Saving", "saving"),
    guide!("Project", "Recovery", "recovery"),
    guide!("Project", "Agent access", "agent-access"),
];

/// Whether guide `g` holds `find` (lower case) in its title, in either language.
fn titled(g: &Guide, find: &str) -> bool {
    crate::text::label(g.title).to_lowercase().contains(find) || g.title.to_lowercase().contains(find)
}

/// Whether guide `i` holds `find` (lower case) in its text.
fn tells(i: usize, find: &str) -> bool {
    static TEXTS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    let texts = TEXTS.get_or_init(|| GUIDES.iter().map(|g| g.text.to_lowercase()).collect());
    texts.get(i).is_some_and(|t| t.contains(find))
}

/// The guide's place in [`GUIDES`] by its file name.
fn guide_at(file: &str) -> usize {
    GUIDES.iter().position(|g| g.file == file).unwrap_or(0)
}

/// A check or a group of checks, as the list picks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topic {
    Group(CheckGroup),
    Check(CheckKind),
}

impl Topic {
    fn group(self) -> CheckGroup {
        match self {
            Topic::Group(g) => g,
            Topic::Check(k) => k.group(),
        }
    }

    /// The guide it is in and its heading there; no heading for a group, whose page is its own.
    fn place(self) -> (usize, Option<&'static str>) {
        let heading = match self {
            Topic::Group(_) => None,
            Topic::Check(k) => Some(k.words()),
        };
        (page_of(self.group()), heading)
    }
}

/// A row of Help's list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    Head(&'static str),
    Guide(usize),
    Topic(Topic),
}

/// The list's rows with `find` (lower case) typed and `topic` picked. With nothing typed: every guide under its group, and
/// under Checks each group of checks, the picked one with its checks below it. Else what is found, the nearest first: the
/// guides with it in their title, those with it in their text, then the checks.
fn lines(find: &str, topic: Option<Topic>, has_opc_ua: bool) -> Vec<Line> {
    let is_here = |g: &Guide| has_opc_ua || g.file != OF_OPC_UA;
    let mut checks = check_lines(find, topic);
    if !checks.is_empty() {
        checks.insert(0, Line::Head(CHECKS));
    }
    let guides = GUIDES.iter().enumerate().filter(|(_, g)| g.group != CHECKS && is_here(g));
    if !find.is_empty() {
        let (first, rest): (Vec<_>, Vec<_>) = guides.partition(|(_, g)| titled(g, find));
        let rest = rest.into_iter().filter(|(i, _)| tells(*i, find));
        return first.into_iter().chain(rest).map(|(i, _)| Line::Guide(i)).chain(checks).collect();
    }
    let mut out = Vec::new();
    let mut group = "";
    for (i, g) in GUIDES.iter().enumerate().filter(|(_, g)| is_here(g)) {
        if g.group != group {
            group = g.group;
            if group == CHECKS {
                out.append(&mut checks);
            } else {
                out.push(Line::Head(group));
            }
        }
        if group != CHECKS {
            out.push(Line::Guide(i));
        }
    }
    out
}

fn check_lines(find: &str, topic: Option<Topic>) -> Vec<Line> {
    let said = |k: &CheckKind| {
        k.name().contains(find) || k.words().to_lowercase().contains(find) || crate::checks::kind_words(*k).to_lowercase().contains(find)
    };
    let mut out = Vec::new();
    for g in CheckGroup::ALL {
        let open = topic.is_some_and(|t| t.group() == g);
        let shown = CheckKind::ALL.iter().filter(|k| k.group() == g && if find.is_empty() { open } else { said(k) });
        let mut kinds: Vec<Line> = shown.map(|k| Line::Topic(Topic::Check(*k))).collect();
        let named = find.is_empty() || g.label().to_lowercase().contains(find) || crate::text::label(g.label()).to_lowercase().contains(find);
        let page = page_of(g);
        if named || !kinds.is_empty() || GUIDES.get(page).is_some_and(|p| titled(p, find) || tells(page, find)) {
            out.push(Line::Topic(Topic::Group(g)));
            out.append(&mut kinds);
        }
    }
    out
}

/// The guide for a workspace and its tab.
pub(crate) fn guide_for(w: Workspace, tab: Tab) -> usize {
    guide_at(match (w, tab) {
        (Workspace::Draw, Tab::Pages) => "pages",
        (Workspace::Draw, Tab::Check) => "checks",
        (Workspace::Draw, _) => "drawing",
        (Workspace::Devices, _) => "devices",
        (Workspace::Terminals, _) => "terminal-strips",
        (Workspace::Plc, _) => "plc",
        (Workspace::Wiring, Tab::Cables) => "cables",
        (Workspace::Wiring, Tab::Connectors) => "connectors",
        (Workspace::Wiring, _) => "wires",
        (Workspace::Panels, Tab::ThreeD) => "panel-3d",
        (Workspace::Panels, _) => "panel-layout",
        (Workspace::Calculations, _) => "power",
        (Workspace::Library, _) => "library",
        (Workspace::Simulation, _) => "simulation",
        (Workspace::Release, Tab::Revisions) => "releases",
        (Workspace::Release, _) => "publish",
    })
}

impl App {
    /// Open Help at the guide of the workspace shown (Quick start with no project open).
    pub fn open_help(&mut self) {
        let guide = if self.project_open() { guide_for(self.shell.state.workspace, self.shell.state.tab()) } else { 0 };
        self.show_help(guide, None);
    }

    /// Open Help at the quick start.
    pub(crate) fn open_quick_start(&mut self) {
        self.shell.home.guides.clear();
        self.show_help(guide_at("quick-start"), None);
    }

    /// Open Help at what check `kind` means.
    pub fn open_help_on(&mut self, kind: CheckKind) {
        let topic = Topic::Check(kind);
        // What was typed in the search may hide it from the list.
        self.shell.home.guides.clear();
        self.show_help(topic.place().0, Some(topic));
    }

    fn show_help(&mut self, guide: usize, topic: Option<Topic>) {
        let home = &mut self.shell.home;
        (home.guide, home.topic) = (guide, topic);
        let heading = topic.and_then(|t| t.place().1).map(links::slug);
        home.reading.go(To::Heading(heading.unwrap_or_default()));
        home.reading.trail.clear();
        home.view = crate::shell::home::View::Learn;
        home.open = true;
    }

    /// Open what `link`, clicked in the guide shown, goes to. `at`: how far down that guide is scrolled.
    fn follow(&mut self, ctx: &egui::Context, link: &str, at: f32) {
        let home = &mut self.shell.home;
        let Some(from) = GUIDES.get(home.guide) else { return };
        match links::target(from.path, link) {
            Target::Web(address) => crate::shell::web::open(ctx, &address),
            Target::Guide(guide, heading) => {
                home.reading.trail.push(Left { guide: home.guide, topic: home.topic, at });
                // What was typed in the search may hide it from the list.
                home.guides.clear();
                (home.guide, home.topic) = (guide, topic_at(guide, &heading));
                home.reading.go(To::Heading(heading));
            }
        }
    }

    /// Return to where the last link was clicked.
    fn back(&mut self) {
        let home = &mut self.shell.home;
        if let Some(left) = home.reading.trail.pop() {
            (home.guide, home.topic) = (left.guide, left.topic);
            home.reading.go(To::Place(left.at));
        }
    }
}

/// Where a guide is read: what the next frame brings into view, and the way back.
#[derive(Default)]
pub(crate) struct Reading {
    /// Only for the next frame: after it the list and the text stay where they are scrolled.
    go: Option<To>,
    /// Where each link followed was clicked, the last one at the end.
    trail: Vec<Left>,
    pictures: pictures::Pictures,
}

impl Reading {
    fn go(&mut self, to: To) {
        self.go = Some(to);
    }
}

/// A place in a guide.
#[derive(Debug, Clone, PartialEq)]
enum To {
    /// The heading a link names so; empty: the top.
    Heading(String),
    /// So far down.
    Place(f32),
}

/// A place that was left by a link.
struct Left {
    guide: usize,
    topic: Option<Topic>,
    at: f32,
}

/// What the list picks for a heading of `guide`, when it is a page of checks: the check, or its group.
fn topic_at(guide: usize, heading: &str) -> Option<Topic> {
    let group = CheckGroup::ALL.into_iter().find(|g| page_of(*g) == guide)?;
    let check = CheckKind::ALL.iter().copied().find(|k| k.group() == group && links::slug(k.words()) == heading);
    Some(check.map_or(Topic::Group(group), Topic::Check))
}

/// One row of the list. Returns whether it was clicked.
fn list_row(ui: &mut egui::Ui, line: Line, on: bool) -> bool {
    let s = ecad_widgets::SHELL;
    let col = ecad_widgets::color;
    let (words, id, lead) = match line {
        Line::Head(name) => {
            ui.label(egui::RichText::new(crate::text::label(name)).font(bar::font(ui, ui_type::CAPTION)).color(col(s.text_3)));
            return false;
        }
        Line::Guide(i) => {
            let Some(g) = GUIDES.get(i) else { return false };
            (crate::text::label(g.title).to_string(), format!("ecad.help.guide.{}", g.file), space::M)
        }
        Line::Topic(Topic::Group(g)) => (crate::text::label(g.label()).to_string(), format!("ecad.help.checks.{}", g.label()), space::M),
        Line::Topic(Topic::Check(k)) => (crate::checks::kind_words(k), format!("ecad.help.check.{}", k.name()), space::XL),
    };
    let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_H), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, &words));
    ecad_widgets::prim::author_id(&resp, &id);
    if on {
        ecad_widgets::prim::picked(ui.painter(), r, ecad_widgets::tokens::radius::ROW);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, ecad_widgets::style::corner(4.0), col(s.hover));
    }
    // A check's words are often longer than the list is wide: cut, with the whole in the tip.
    let mut job = LayoutJob::simple_singleline(words.clone(), bar::font(ui, ui_type::BODY), col(if on { s.text } else { s.text_2 }));
    job.wrap = egui::text::TextWrapping::truncate_at_width((r.width() - lead - space::S).max(0.0));
    let galley = ui.painter().layout_job(job);
    let cut = galley.elided;
    ui.painter().galley(egui::pos2(r.left() + lead, r.center().y - galley.size().y / 2.0), galley, col(s.text_2));
    let resp = if cut { resp.on_hover_text(words) } else { resp };
    resp.clicked()
}

/// Home's Help view in `ui`: the guides in groups at the left, the picked guide at the right.
pub(crate) fn view(t: &mut App, ui: &mut egui::Ui) {
    let s = ecad_widgets::SHELL;
    let col = ecad_widgets::color;
    let find = t.shell.home.guides.trim().to_lowercase();
    let picked = t.shell.home.guide.min(GUIDES.len() - 1);
    let topic = t.shell.home.topic;
    let has_opc_ua = t.has_opc_ua();
    let go = t.shell.home.reading.go.take();
    let mut pick = None;
    let rect = ui.available_rect_before_wrap();
    let list = egui::Rect::from_min_size(rect.min, egui::vec2(LIST_W, rect.height()));
    let text = egui::Rect::from_min_max(egui::pos2(list.right() + space::XL, rect.top()), rect.max);
    ui.painter().vline(list.right() + space::M, rect.y_range(), egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, col(s.line)));
    crate::shell::in_rect(ui, list, "ecad.help.list", |ui| {
        let lines = lines(&find, topic, has_opc_ua);
        let on = topic.map_or(Line::Guide(picked), Line::Topic);
        let jump = lines.iter().position(|l| *l == on).filter(|_| go.is_some());
        ui.add_space(space::M);
        if lines.is_empty() {
            ui.label(egui::RichText::new(tr!("shell.help.no_guide_has_that_in_its")).font(bar::font(ui, ui_type::SMALL)).color(col(s.text_3)));
        }
        ecad_widgets::paging::list(ui, egui::Id::unique("ecad.help.list.scroll"), lines.len(), ROW_H, jump, |ui, row| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if let Some(line) = lines.get(row)
                && list_row(ui, *line, *line == on)
            {
                pick = Some(*line);
            }
        });
    });
    let mut back = false;
    let mut clicked = None;
    let mut at = 0.0;
    let reading = &mut t.shell.home.reading;
    let guide = &GUIDES[picked];
    crate::shell::in_rect(ui, text, "ecad.help.text", |ui| {
        if let Some(from) = reading.trail.last().and_then(|l| GUIDES.get(l.guide)) {
            ui.add_space(space::M);
            let r = ui.add(prim::Button::new(&tr!("shell.help.back_to", guide = crate::text::label(from.title))).small());
            prim::author_id(&r, BACK);
            back = r.clicked();
        }
        let mut area = egui::ScrollArea::vertical().id_salt(("ecad.help.text.scroll", picked)).auto_shrink([false, false]);
        let heading = match &go {
            Some(To::Heading(named)) => links::heading_at(guide.text, named),
            _ => None,
        };
        match go {
            Some(To::Place(y)) => area = area.vertical_scroll_offset(y),
            Some(To::Heading(_)) if heading.is_none() => area = area.vertical_scroll_offset(0.0),
            _ => {}
        }
        reading.pictures.of(picked);
        let shown = area.show(ui, |ui| {
            ui.add_space(space::L);
            if crate::text::current() != "en" {
                ui.label(egui::RichText::new(tr!("shell.help.the_guides_are_in_english")).font(bar::font(ui, ui_type::SMALL)).color(col(s.text_3)));
                ui.add_space(space::S);
            }
            clicked = text::show(ui, guide.text, heading, &mut reading.pictures);
            ui.add_space(space::XL);
        });
        at = shown.state.clamped_offset().y;
    });
    match pick {
        Some(Line::Guide(i)) => {
            (t.shell.home.guide, t.shell.home.topic) = (i, None);
            t.shell.home.reading.trail.clear();
        }
        Some(Line::Topic(topic)) => t.show_help(topic.place().0, Some(topic)),
        Some(Line::Head(_)) | None => {}
    }
    if back {
        t.back();
    } else if let Some(link) = clicked {
        t.follow(ui.ctx(), &link, at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A program without OPC UA says no word of it, in Help and in What's new.
    #[test]
    fn the_guide_of_opc_ua_is_listed_only_where_the_program_has_it() {
        let guide = Line::Guide(guide_at(OF_OPC_UA));
        assert_eq!(GUIDES[guide_at(OF_OPC_UA)].file, OF_OPC_UA);
        for find in ["", "opc ua"] {
            assert!(lines(find, None, true).contains(&guide) && !lines(find, None, false).contains(&guide), "{find}");
        }
        let others = GUIDES.iter().filter(|g| g.file != OF_OPC_UA && (g.text.contains("OPC UA") || g.text.contains("opc-ua")));
        assert_eq!(others.map(|g| g.file).collect::<Vec<_>>(), Vec::<&str>::new());
        let areas = crate::shell::whats_new::areas();
        let said: Vec<&str> = areas.iter().filter(|a| format!("{a:?}").contains("OPC UA")).map(|a| a.name.as_str()).collect();
        assert_eq!(said, [crate::shell::whats_new::OF_OPC_UA]);
    }

    /// A check with no topic would open Help at the top of a long page: write its topic on its group's page.
    #[test]
    fn every_check_has_its_topic_on_its_groups_page() {
        let headings = |page: usize| GUIDES[page].text.lines().filter_map(links::heading).filter(|(depth, _)| *depth == 2).map(|(_, words)| words);
        let missing: Vec<_> = CheckKind::ALL.iter().filter(|k| headings(page_of(k.group())).filter(|w| *w == k.words()).count() != 1).collect();
        assert!(missing.is_empty(), "checks with no topic, or with two: {missing:?}");
        for g in CheckGroup::ALL {
            let stray: Vec<_> = headings(page_of(g)).filter(|w| !CheckKind::ALL.iter().any(|k| k.group() == g && k.words() == *w)).collect();
            assert!(stray.is_empty(), "topics of no check of {g:?}: {stray:?}");
        }
    }

    #[test]
    fn a_search_lists_guides_by_title_then_by_text_then_the_checks() {
        let found = lines("cable", None, false);
        let rank = |l: &Line| match l {
            Line::Guide(i) if titled(&GUIDES[*i], "cable") => 0,
            Line::Guide(_) => 1,
            Line::Head(_) | Line::Topic(_) => 2,
        };
        let ranks: Vec<_> = found.iter().map(rank).collect();
        assert!(ranks.is_sorted(), "{found:?}");
        assert!([0, 1, 2].iter().all(|r| ranks.contains(r)), "{found:?}");
    }
}
