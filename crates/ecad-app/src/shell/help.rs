//! Help: the user guides, read inside ECAD. The guides are the files of `docs/user`, built into the program,
//! so what Help shows is the guide of this build and needs nothing else on the computer. Home's **Help** view
//! starts with a few large topics ([`topics`]); a topic opens at its first page. F1 opens the guide of the workspace shown.
//!
//! The checks are one page ([`checks`]): a table for each group, and a page of its own for each check, which is the check's
//! part of its group's file. A row's **?** on the Checks screen opens the check it is of ([`App::open_help_on`]).
//!
//! # Semantics
//! - Over the page stand **Back** and **Forward**: every page opened, by whatever way, can be gone back to, at the place it was
//!   scrolled to. The contents only scroll, so they add nothing to go back to.
//! - The column at the left has the pages of the topic, then the headings of the page shown, the one being read marked. With
//!   something typed in Home's search box it has what is found: the guides with it in their title, those with it in their
//!   text, then the checks. One picked opens at the first place found, and every place is marked in the text.
//! - A guide is read into blocks ([`text`]), and a frame draws those in view ([`page`]).
//! - A link to a guide or a heading opens it here. Any other link opens in the browser ([`links`]).
//! - The guides are in English. In another interface language a line at the top says so.
//! - A check's page is under the heading with the check's own words ([`CheckKind::words`]).

mod checks;
mod column;
mod links;
pub(crate) mod page;
pub(crate) mod pictures;
pub(crate) mod text;
mod topics;

use std::sync::OnceLock;

use ecad_model::objects::checks::{CheckGroup, CheckKind};
use ecad_text_macros::tr;
use ecad_widgets::prim::{self, IconButton};
use ecad_widgets::tokens::{Icon, line, size, space, ui_type};
use eframe::egui::{self, Rect, Stroke, pos2, vec2};

use crate::shell::app::App;
use crate::shell::bar;
use crate::shell::{Tab, Workspace};

use column::Line;
use links::Target;
use page::Laid;
use text::Block;
use topics::Topic;

/// The bar over the page, and the width of the column at the left.
const BAR_H: f32 = 40.0;
const COLUMN_W: f32 = 240.0;
/// Stable ids of the bar's buttons.
const BACK: &str = "ecad.help.back";
const FORWARD: &str = "ecad.help.forward";
const START: &str = "ecad.help.start";
/// Which of the places found is shown, `2 of 5`.
const PLACES: &str = "ecad.help.places";
const NEXT: &str = "ecad.help.next_place";
const PREVIOUS: &str = "ecad.help.previous_place";

/// One guide: its topic, its title, its file's name and its text.
struct Guide {
    topic: Topic,
    /// The group of checks it has the pages of.
    group: Option<CheckGroup>,
    title: &'static str,
    file: &'static str,
    /// Its file, from the repository's root.
    path: &'static str,
    text: &'static str,
}

/// The guide that is listed only in a program that was built with what it is about ([`App::has_opc_ua`]).
const OF_OPC_UA: &str = "opc-ua";

impl Guide {
    /// Whether it is listed in this program.
    fn is_here(&self, has_opc_ua: bool) -> bool {
        has_opc_ua || self.file != OF_OPC_UA
    }
}

macro_rules! guide {
    ($topic:ident, $title:literal, $file:literal) => {
        guide!($topic, $title, $file, concat!("docs/user/", $file, ".md"))
    };
    ($topic:ident, $title:literal, $file:literal, $path:expr) => {
        Guide { topic: Topic::$topic, group: None, title: $title, file: $file, path: $path, text: include_str!(concat!("../../../../", $path)) }
    };
}

/// The file with the pages of a group of checks.
macro_rules! checks {
    ($group:ident, $title:literal, $file:literal) => {
        Guide { group: Some(CheckGroup::$group), ..guide!(Checks, $title, $file) }
    };
}

/// Every guide, in the order its topic lists it.
const GUIDES: &[Guide] = &[
    guide!(Start, "Quick start", "quick-start"),
    guide!(Start, "The workspace", "workspace"),
    guide!(Start, "The panels", "panels"),
    guide!(Draw, "Drawing", "drawing"),
    guide!(Draw, "Pages", "pages"),
    guide!(Draw, "Single-line drawings", "single-line"),
    guide!(Draw, "Devices", "devices"),
    guide!(Draw, "References", "references"),
    guide!(Draw, "Locations", "locations"),
    guide!(Draw, "Properties", "properties"),
    guide!(Draw, "Styles", "styles"),
    guide!(Draw, "Images", "images"),
    guide!(Draw, "A background drawing", "background-drawing"),
    guide!(Draw, "Library", "library"),
    guide!(Cables, "Wires", "wires"),
    guide!(Cables, "Cables", "cables"),
    guide!(Cables, "Terminal strips", "terminal-strips"),
    guide!(Cables, "Connectors", "connectors"),
    guide!(Plc, "PLC", "plc"),
    guide!(Plc, "A PLC over OPC UA", "opc-ua"),
    guide!(Panels, "Panel layout", "panel-layout"),
    guide!(Panels, "Panel layout in 3D", "panel-3d"),
    guide!(Checks, "How Checks works", "checks"),
    guide!(Checks, "Circuits", "circuits"),
    guide!(Checks, "Simulation", "simulation"),
    guide!(Checks, "Power and heat", "power"),
    checks!(Faults, "Wiring that can't work", "checks/wiring"),
    checks!(Wires, "Wires, nets and numbers", "checks/nets"),
    checks!(Devices, "Devices, tags, locations and functions", "checks/devices"),
    checks!(Parts, "Parts and the BOM", "checks/parts"),
    checks!(Ratings, "Ratings", "checks/ratings"),
    checks!(TerminalStrips, "Terminal strips", "checks/terminals"),
    checks!(Cables, "Cables", "checks/cables"),
    checks!(Plc, "PLC", "checks/plc"),
    checks!(Connectors, "Connectors", "checks/connectors"),
    checks!(Pages, "Pages, styles and title blocks", "checks/pages"),
    checks!(Panel, "Panel layout", "checks/panel"),
    checks!(Power, "Power and heat", "checks/power"),
    guide!(Release, "Publish", "publish"),
    guide!(Release, "Reports", "reports"),
    guide!(Release, "Labels", "labels"),
    guide!(Release, "Releases", "releases"),
    guide!(Projects, "Projects", "projects"),
    guide!(Projects, "Saving", "saving"),
    guide!(Projects, "Recovery", "recovery"),
    guide!(Projects, "History", "history"),
    guide!(Projects, "Agent access", "agent-access"),
    guide!(Projects, "Commands and scripts", "scripts"),
    guide!(Words, "Glossary", "glossary", "docs/reference/glossary.md"),
];

/// The guide's place in [`GUIDES`] by its file name.
fn guide_at(file: &str) -> usize {
    GUIDES.iter().position(|g| g.file == file).unwrap_or(0)
}

/// The file with the pages of `group`.
fn page_of(group: CheckGroup) -> usize {
    GUIDES.iter().position(|g| g.group == Some(group)).unwrap_or(0)
}

/// Guide `i` read into its blocks, once.
fn blocks_of_guide(i: usize) -> &'static [Block] {
    static READ: [OnceLock<Vec<Block>>; GUIDES.len()] = [const { OnceLock::new() }; GUIDES.len()];
    let Some((read, guide)) = READ.get(i).zip(GUIDES.get(i)) else { return &[] };
    read.get_or_init(|| text::blocks(guide.text))
}

/// The part of its group's file that is about check `kind`, its heading first.
fn blocks_of_check(kind: CheckKind) -> &'static [Block] {
    let all = blocks_of_guide(page_of(kind.group()));
    let topic = |b: &Block| b.heading() == Some(2);
    let Some(from) = all.iter().position(|b| topic(b) && b.plain == kind.words()) else { return &[] };
    let to = all.iter().skip(from + 1).position(topic).map_or(all.len(), |n| from + 1 + n);
    all.get(from..to).unwrap_or_default()
}

/// What Help shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Page {
    /// The topics.
    #[default]
    Start,
    /// A guide, by its place in the list of them.
    Guide(usize),
    /// The checks, by their groups.
    Checks,
    Check(CheckKind),
}

impl Page {
    fn topic(self) -> Option<Topic> {
        match self {
            Page::Start => None,
            Page::Guide(i) => GUIDES.get(i).map(|g| g.topic),
            Page::Checks | Page::Check(_) => Some(Topic::Checks),
        }
    }

    fn title(self) -> String {
        match self {
            Page::Start => tr!("shell.help.start").to_string(),
            Page::Guide(i) => GUIDES.get(i).map_or("", |g| crate::text::label(g.title)).to_string(),
            Page::Checks => tr!("cables.list.checks").to_string(),
            Page::Check(k) => crate::checks::kind_words(k),
        }
    }

    /// Its text; none for a page that is no guide.
    fn blocks(self) -> &'static [Block] {
        match self {
            Page::Start | Page::Checks => &[],
            Page::Guide(i) => blocks_of_guide(i),
            Page::Check(k) => blocks_of_check(k),
        }
    }

    /// The guide its text is in.
    fn guide(self) -> Option<usize> {
        match self {
            Page::Start | Page::Checks => None,
            Page::Guide(i) => Some(i),
            Page::Check(k) => Some(page_of(k.group())),
        }
    }

    /// The page a link to `heading` of guide `i` opens, and the place in it: a file of checks is read a check at a time.
    fn linked(i: usize, heading: String) -> (Page, To) {
        let Some(group) = GUIDES.get(i).and_then(|g| g.group) else { return (Page::Guide(i), To::Heading(heading)) };
        match CheckKind::ALL.iter().copied().find(|k| k.group() == group && links::slug(k.words()) == heading) {
            Some(k) => (Page::Check(k), To::Top),
            None => (Page::Checks, To::Group(group)),
        }
    }
}

/// The page for a workspace and its tab.
fn page_for(w: Workspace, tab: Tab) -> Page {
    let file = match (w, tab) {
        (Workspace::Release, Tab::Checks) => return Page::Checks,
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
        (Workspace::Release, Tab::Labels) => "labels",
        (Workspace::Release, _) => "publish",
    };
    Page::Guide(guide_at(file))
}

/// A place in a page.
#[derive(Debug, Clone, PartialEq)]
enum To {
    Top,
    /// The heading a link names so; empty: the top.
    Heading(String),
    Block(usize),
    /// The first place the search finds.
    Found,
    /// So far down.
    At(f32),
    /// The table of a group of checks.
    Group(CheckGroup),
}

/// A page that was left, and how far down it was.
struct Left {
    page: Page,
    at: f32,
}

/// Where Help is read.
#[derive(Default)]
pub(crate) struct Reading {
    page: Page,
    /// Only for the next frame: after it the column and the text stay where they are scrolled.
    go: Option<To>,
    /// How far down the page is scrolled.
    at: f32,
    back: Vec<Left>,
    forward: Vec<Left>,
    /// The page's text as it is laid out.
    laid: Option<(Page, Laid)>,
    found: Found,
    folds: checks::Folds,
    column: column::Listed,
    pictures: pictures::Pictures,
    /// How many blocks and rows of the page the last frame drew.
    drawn: usize,
}

/// The blocks of a page that hold what is typed in the search.
#[derive(Default)]
struct Found {
    page: Page,
    find: String,
    blocks: Vec<usize>,
    /// The one gone to last.
    now: usize,
}

impl Found {
    fn read(&mut self, page: Page, find: &str) {
        if self.page != page || self.find != find {
            let blocks = if find.is_empty() { Vec::new() } else { holding(page.blocks(), find).collect() };
            *self = Found { page, find: find.to_string(), blocks, now: 0 };
        }
    }
}

/// Which of `blocks` hold `find`.
fn holding(blocks: &[Block], find: &str) -> impl Iterator<Item = usize> {
    blocks.iter().enumerate().filter(move |(_, b)| b.holds(find)).map(|(i, _)| i)
}

impl Reading {
    /// Open `page` at `to`, with the one left kept to go back to.
    fn open(&mut self, page: Page, to: To) {
        if page != self.page || matches!(to, To::Heading(_)) {
            self.back.push(Left { page: self.page, at: self.at });
            self.forward.clear();
        }
        self.show(page, to);
    }

    fn show(&mut self, page: Page, to: To) {
        if let To::Group(group) = to {
            self.folds.open(group);
        }
        self.page = page;
        self.go = Some(to);
    }

    /// Go back one page, or forward one.
    fn turn(&mut self, forward: bool) {
        let (from, onto) = if forward { (&mut self.forward, &mut self.back) } else { (&mut self.back, &mut self.forward) };
        if let Some(left) = from.pop() {
            onto.push(Left { page: self.page, at: self.at });
            self.show(left.page, To::At(left.at));
        }
    }
}

impl App {
    /// Open Help at the guide of the workspace shown (Quick start with no project open).
    pub fn open_help(&mut self) {
        let quick = Page::Guide(guide_at("quick-start"));
        let page = if self.project_open() { page_for(self.shell.state.workspace, self.shell.state.tab()) } else { quick };
        self.show_help(page);
    }

    /// Open Help at the quick start.
    pub(crate) fn open_quick_start(&mut self) {
        self.show_help(Page::Guide(guide_at("quick-start")));
    }

    /// Open Help at what check `kind` means.
    pub fn open_help_on(&mut self, kind: CheckKind) {
        self.show_help(Page::Check(kind));
    }

    /// How many paragraphs, headings and rows of the page the last frame of Help drew.
    pub fn help_drawn(&self) -> usize {
        self.shell.home.reading.drawn
    }

    fn show_help(&mut self, page: Page) {
        let home = &mut self.shell.home;
        // The column shows the page's own contents, not what was found before.
        home.guides.clear();
        home.reading.open(page, To::Top);
        home.view = crate::shell::home::View::Learn;
        home.open = true;
    }

    /// Open what `link`, clicked in guide `from`, goes to.
    pub(crate) fn follow_help(&mut self, ctx: &egui::Context, from: &str, link: &str) {
        match links::target(from, link) {
            Target::Web(address) => crate::shell::web::open(ctx, &address),
            Target::Guide(guide, heading) => {
                let home = &mut self.shell.home;
                home.guides.clear();
                let (page, to) = Page::linked(guide, heading);
                home.reading.open(page, to);
                home.view = crate::shell::home::View::Learn;
            }
        }
    }
}

/// What was clicked in one frame.
enum Do {
    Turn(bool),
    Open(Page, To),
    /// Bring this block of the page into view.
    Scroll(usize),
    /// Go to the next place found, or the one before.
    Place(bool),
    /// A link, and the guide it stands in.
    Follow(usize, String),
}

/// Home's Help view in `ui`.
pub(crate) fn view(t: &mut App, ui: &mut egui::Ui) {
    let (s, col) = (ecad_widgets::SHELL, ecad_widgets::color);
    let find = text::lower(t.shell.home.guides.trim());
    let has_opc_ua = t.has_opc_ua();
    let reading = &mut t.shell.home.reading;
    reading.found.read(reading.page, &find);
    let mut todo = None;
    let rect = ui.available_rect_before_wrap();
    let rule = Stroke::new(line::HAIRLINE_PX, col(s.line));
    let top = Rect::from_min_size(rect.min, vec2(rect.width(), BAR_H));
    ui.painter().hline(rect.x_range(), top.bottom(), rule);
    show_bar(ui, top, reading, &mut todo);
    let mut body = rect.with_min_y(top.bottom() + line::HAIRLINE_PX);
    if reading.page != Page::Start || !find.is_empty() {
        let left = body.with_max_x(body.left() + COLUMN_W);
        ui.painter().vline(left.right() + space::M, body.y_range(), rule);
        body.min.x = left.right() + space::M + space::XL;
        // The heading being read: the last one over the place a jump to it brings it to.
        let headings = reading.page.blocks().iter().enumerate().filter(|(_, b)| b.heading().is_some()).map(|(i, _)| i);
        let section = reading.laid.as_ref().filter(|(p, _)| *p == reading.page).and_then(|(_, l)| l.last_over(headings, reading.at + space::M));
        let (page, goes) = (reading.page, reading.go.is_some());
        let column = &mut reading.column;
        if let Some(line) = crate::shell::in_rect(ui, left, "ecad.help.list", |ui| column::show(ui, column, page, section, &find, goes, has_opc_ua)) {
            todo = match line {
                Line::Page(page) if find.is_empty() => Some(Do::Open(page, To::Top)),
                Line::Page(page) => Some(Do::Open(page, To::Found)),
                Line::Group(g) => Some(Do::Open(Page::Checks, To::Group(g))),
                Line::Heading(i) => Some(Do::Scroll(i)),
                Line::Head(_) => None,
            };
        }
    }
    let shown = crate::shell::in_rect(ui, body, "ecad.help.text", |ui| show_page(ui, reading, &find, has_opc_ua));
    match shown.or(todo) {
        None => {}
        Some(Do::Turn(forward)) => reading.turn(forward),
        Some(Do::Open(page, to)) => {
            reading.open(page, to);
            reading.found.now = 0;
        }
        Some(Do::Scroll(block)) => reading.go = Some(To::Block(block)),
        Some(Do::Place(next)) => {
            let n = reading.found.blocks.len().max(1);
            reading.found.now = (reading.found.now + if next { 1 } else { n - 1 }) % n;
            reading.go = reading.found.blocks.get(reading.found.now).map(|b| To::Block(*b));
        }
        Some(Do::Follow(guide, link)) => {
            let from = GUIDES.get(guide).map_or("", |g| g.path);
            t.follow_help(ui.ctx(), from, &link);
        }
    }
}

/// Back, Forward and the start page, where the page stands, and the places found in it.
fn show_bar(ui: &mut egui::Ui, rect: Rect, reading: &Reading, todo: &mut Option<Do>) {
    let s = ecad_widgets::SHELL;
    let mut row =
        ui.new_child(egui::UiBuilder::new().id_salt("ecad.help.bar").max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
    row.spacing_mut().item_spacing.x = space::S;
    let none = tr!("shell.help.no_page_there");
    let buttons = [
        (BACK, tr!("library.search.back"), !reading.back.is_empty(), Do::Turn(false)),
        (FORWARD, tr!("keys.name.forward"), !reading.forward.is_empty(), Do::Turn(true)),
        (START, tr!("shell.help.start"), reading.page != Page::Start, Do::Open(Page::Start, To::Top)),
    ];
    for (id, words, on, does) in buttons {
        let button = prim::Button::new(words).small();
        let r = row.add(if on { button } else { button.disabled(none) });
        prim::author_id(&r, id);
        if on && r.clicked() {
            *todo = Some(does);
        }
    }
    let mut end = rect.right();
    if !reading.found.blocks.is_empty() {
        let (n, of) = (reading.found.now + 1, reading.found.blocks.len());
        let mut right =
            ui.new_child(egui::UiBuilder::new().id_salt("ecad.help.places").max_rect(rect).layout(egui::Layout::right_to_left(egui::Align::Center)));
        for (id, icon, words, next) in
            [(NEXT, Icon::ChevronDown, tr!("shell.help.next_place"), true), (PREVIOUS, Icon::ChevronUp, tr!("shell.help.previous_place"), false)]
        {
            let r = right.add(IconButton::new(icon, words)).on_hover_text(words);
            prim::author_id(&r, id);
            if r.clicked() {
                *todo = Some(Do::Place(next));
            }
        }
        let count = tr!("shell.help.place_n_of", n = n, of = of).to_string();
        let r = right.label(egui::RichText::new(count).font(bar::font(&right, ui_type::SMALL)).color(ecad_widgets::color(s.text_2)));
        prim::author_id(&r, PLACES);
        end = right.min_rect().left();
    }
    // Where the page stands, in the room between.
    if let Some(topic) = reading.page.topic() {
        let mut steps = vec![topic.name().to_string()];
        if let Page::Check(k) = reading.page {
            steps.push(crate::text::label(k.group().label()).to_string());
        }
        steps.push(reading.page.title());
        steps.dedup();
        let x = row.min_rect().right() + space::L;
        let ink = ecad_widgets::color(s.text_3);
        let g = ecad_widgets::table::cells::fitted(ui, &steps.join(" \u{203a} "), ui_type::SMALL, ink, (end - x - space::L).max(0.0));
        ui.painter().galley(pos2(x, rect.center().y - g.size().y / 2.0), g, ink);
    }
}

/// The page itself, in the room beside the column.
fn show_page(ui: &mut egui::Ui, reading: &mut Reading, find: &str, has_opc_ua: bool) -> Option<Do> {
    let page = reading.page;
    let go = reading.go.take();
    reading.drawn = 0;
    if page == Page::Start {
        reading.at = 0.0;
        return topics::show(ui, has_opc_ua).map(|p| Do::Open(p, To::Top));
    }
    if crate::text::current() != "en" {
        ui.add_space(space::S);
        let s = ecad_widgets::SHELL;
        ui.label(
            egui::RichText::new(tr!("shell.help.the_guides_are_in_english")).font(bar::font(ui, ui_type::SMALL)).color(ecad_widgets::color(s.text_3)),
        );
    }
    let mut area = egui::ScrollArea::vertical().id_salt(("ecad.help.text.scroll", page.guide())).auto_shrink([false, false]);
    if let Page::Checks = page {
        match go {
            Some(To::At(y)) => area = area.vertical_scroll_offset(y),
            Some(To::Top) => area = area.vertical_scroll_offset(0.0),
            _ => {}
        }
        let to = if let Some(To::Group(g)) = go { Some(g) } else { None };
        let shown = area.show(ui, |ui| {
            ui.add_space(space::L);
            checks::show(ui, &mut reading.folds, to, &mut reading.pictures, &mut reading.drawn)
        });
        reading.at = shown.state.clamped_offset().y;
        let asked = shown.inner;
        return asked.check.map(|k| Do::Open(Page::Check(k), To::Top)).or(asked.link.map(|(guide, link)| Do::Follow(guide, link)));
    }
    let blocks = page.blocks();
    let guide = page.guide().unwrap_or_default();
    // Clear of the scroll bar.
    let wide = (ui.available_width() - size::CHEVRON).min(page::TEXT_W);
    let laid = match reading.laid.take().filter(|(p, l)| *p == page && l.fits(ui, wide)) {
        Some((_, laid)) => laid,
        None => Laid::new(ui, blocks, wide, usize::from(matches!(page, Page::Check(_)))),
    };
    let block = match go {
        Some(To::Block(i)) => Some(i),
        Some(To::Found) => reading.found.blocks.first().copied(),
        Some(To::Heading(named)) => {
            let nth = GUIDES.get(guide).and_then(|g| links::heading_at(g.text, &named));
            nth.and_then(|n| blocks.iter().enumerate().filter(|(_, b)| b.heading().is_some()).nth(n)).map(|(i, _)| i).or(Some(0))
        }
        Some(To::At(y)) => {
            area = area.vertical_scroll_offset(y);
            None
        }
        Some(To::Top | To::Group(_)) => Some(0),
        None => None,
    };
    if let Some(i) = block {
        area = area.vertical_scroll_offset(if i == 0 { 0.0 } else { laid.top(i) });
    }
    reading.pictures.of(guide);
    let shown = area.show(ui, |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(wide, laid.height + space::L + space::XXL), egui::Sense::hover());
        laid.draw(ui, blocks, rect.min + vec2(0.0, space::L), find, &mut reading.pictures, &mut reading.drawn)
    });
    reading.at = shown.state.clamped_offset().y;
    reading.laid = Some((page, laid));
    shown.inner.map(|link| Do::Follow(guide, link))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A program without OPC UA says no word of it, in Help and in What's new.
    #[test]
    fn the_guide_of_opc_ua_is_listed_only_where_the_program_has_it() {
        let guide = Page::Guide(guide_at(OF_OPC_UA));
        assert_eq!(GUIDES[guide_at(OF_OPC_UA)].file, OF_OPC_UA);
        let is_listed = |has_opc_ua: bool| Topic::Plc.pages(has_opc_ua).any(|p| p == guide);
        assert!(is_listed(true) && !is_listed(false));
        let is_found = |has_opc_ua: bool| column::found("opc ua", has_opc_ua).contains(&Line::Page(guide));
        assert!(is_found(true) && !is_found(false));
        let others = GUIDES.iter().filter(|g| g.file != OF_OPC_UA && (g.text.contains("OPC UA") || g.text.contains("opc-ua")));
        assert_eq!(others.map(|g| g.file).collect::<Vec<_>>(), Vec::<&str>::new());
        let areas = crate::shell::whats_new::releases().iter().flat_map(|r| &r.areas);
        let said: Vec<&str> = areas.filter(|a| format!("{a:?}").contains("OPC UA")).map(|a| a.name.as_str()).collect();
        // Home leaves that area out of every release, so each word of it has to stand there.
        assert!(!said.is_empty() && said.iter().all(|area| *area == crate::shell::whats_new::OF_OPC_UA), "{said:?}");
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

    /// Every guide is on the start page, by its topic, or in the table of the checks.
    #[test]
    fn every_guide_is_in_a_topic() {
        let listed: Vec<Page> = Topic::ALL.into_iter().flat_map(|t| t.pages(true)).collect();
        for (i, g) in GUIDES.iter().enumerate() {
            assert_eq!(listed.contains(&Page::Guide(i)), g.group.is_none(), "{}", g.file);
        }
        assert!(Topic::ALL.into_iter().all(|t| t.pages(false).next().is_some()));
        assert!(CheckGroup::ALL.into_iter().all(|g| GUIDES.iter().filter(|p| p.group == Some(g)).count() == 1));
    }
}
