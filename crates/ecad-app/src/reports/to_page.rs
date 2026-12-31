//! From a list to its page: what a person has chosen on a list, what each page that shows the list shows, and **Add to
//! project** and **Update page**, which put the one on the other.
//!
//! The list is the person's own and the page is the project's: a search, a sort, a group or a hidden column changes no page
//! until it is put there, and nothing here is kept in the project but the page's report. Each choice is an [`Aspect`]; a
//! choice the person has not made leaves the page with what the ready-made list has ([`ListPage::usual`]).
//!
//! **Update map:** the pages are read again when the project changed ([`Pages::sync`]). The note beside the list compares the
//! choices alone; no rows are read for it.

use ecad_electrical::reports::ReportColumn;
use ecad_electrical::reports::commands::report::{PlaceParam, ReportCmd as Report, ReportParams};
use ecad_electrical::reports::kept::{ANY_COLUMN, filter_words};
use ecad_engine::pages::commands::pages::{Newpage, NewpageParams};
use ecad_model::objects::report::{self, Choices, ColumnWord, FilterLine, FilterValue, GroupLine, ListColumn, Place, SortLine, Test};
use ecad_model::{Document, PageId, ReportId, Word};
use ecad_text_macros::tr;
use ecad_widgets::control::Select;
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Kind, Tone};
use eframe::egui;

use crate::reports::report::Names;
use crate::shell::ListsView;
use crate::shell::app::App;

/// The box's stable ids (author ids); a choice's tick is `ecad.topage.keep.<choice>`.
pub const DIALOG_ID: &str = "ecad.topage.dialog";
pub const PLACE: &str = "ecad.topage.place";
pub const PAGE: &str = "ecad.topage.page";
pub const GO: &str = "ecad.topage.go";
pub const CANCEL: &str = "ecad.topage.cancel";
/// The note beside the list, and its button.
pub const NOTE: &str = "ecad.topage.note";
pub const PUSH: &str = "ecad.topage.push";

const FIELD_WIDTH: f32 = 220.0;

/// One of the choices made on a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Aspect {
    Search,
    Filter,
    Sort,
    Group,
    Columns,
}

impl Aspect {
    pub const ALL: [Aspect; 5] = [Aspect::Search, Aspect::Filter, Aspect::Sort, Aspect::Group, Aspect::Columns];

    /// Its name, in the language shown.
    pub fn title(self) -> &'static str {
        match self {
            Aspect::Search => tr!("settings.later.search"),
            Aspect::Filter => tr!("workspace.frame.filter"),
            Aspect::Sort => tr!("reports.to_page.sort"),
            Aspect::Group => tr!("reports.panel.group"),
            Aspect::Columns => tr!("reports.detail.columns"),
        }
    }

    /// The id of its tick in the box.
    pub fn tick(self) -> &'static str {
        match self {
            Aspect::Search => "ecad.topage.keep.search",
            Aspect::Filter => "ecad.topage.keep.filter",
            Aspect::Sort => "ecad.topage.keep.sort",
            Aspect::Group => "ecad.topage.keep.group",
            Aspect::Columns => "ecad.topage.keep.columns",
        }
    }
}

/// What is chosen on a list whose columns are `C`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnScreen<C> {
    /// Words any column contains; empty for no search.
    pub search: String,
    pub filter: Vec<FilterLine<C>>,
    pub sort: Option<SortLine<C>>,
    /// `Some(None)`: no headings; `None`: as the list is without a choice.
    pub group: Option<Option<C>>,
    /// The columns shown, when some are hidden.
    pub columns: Option<Vec<C>>,
}

/// Whether a filter line is a search of any column.
fn is_search<C>(l: &FilterLine<C>) -> bool {
    l.field.is_none() && matches!(l.test, Test::Contains(_))
}

impl<C: Word> OnScreen<C> {
    /// The same choices, each column by its word.
    fn words(&self) -> OnScreen<ColumnWord> {
        OnScreen {
            search: self.search.clone(),
            filter: self.filter.iter().map(|l| FilterLine { field: l.field.map(ColumnWord::of), test: l.test.clone() }).collect(),
            sort: self.sort.as_ref().map(|s| SortLine { field: ColumnWord::of(s.field), descending: s.descending }),
            group: self.group.map(|g| g.map(ColumnWord::of)),
            columns: self.columns.as_ref().map(|c| c.iter().map(|c| ColumnWord::of(*c)).collect()),
        }
    }
}

impl<C: Clone + PartialEq> OnScreen<C> {
    /// Make `to` say of `a` what the list does, or what `usual` does where nothing is chosen. What only a page has stays: its
    /// headings, and a new sheet for each group.
    fn put(&self, a: Aspect, to: &mut Choices<C>, usual: &Choices<C>) {
        match a {
            Aspect::Search | Aspect::Filter => {
                let search = a == Aspect::Search;
                let now: Vec<FilterLine<C>> = if search {
                    let value = FilterValue::new(&ecad_model::naming::text::clip(&self.search, 200)).ok().filter(|v| !v.trim().is_empty());
                    value.map(|v| FilterLine { field: None, test: Test::Contains(v) }).into_iter().collect()
                } else {
                    self.filter.clone()
                };
                let now = if now.is_empty() { usual.filter.iter().filter(|l| is_search(l) == search).cloned().collect() } else { now };
                let (searches, lines): (Vec<_>, Vec<_>) = to.filter.drain(..).partition(is_search);
                let (searches, lines) = if search { (now, lines) } else { (searches, now) };
                to.filter = searches.into_iter().chain(lines).collect();
            }
            Aspect::Sort => to.sort = self.sort.clone().map_or_else(|| usual.sort.clone(), |s| vec![s]),
            Aspect::Group => {
                let field = self.group.clone().unwrap_or_else(|| usual.group.as_ref().map(|g| g.field.clone()));
                if to.group.as_ref().map(|g| &g.field) != field.as_ref() {
                    to.group = field.map(|field| GroupLine { field, new_sheet: false });
                }
            }
            Aspect::Columns => {
                let fields = self.columns.clone().unwrap_or_else(|| usual.columns.iter().map(|c| c.field.clone()).collect());
                let heading = |field: &C| to.columns.iter().find(|c| c.field == *field).and_then(|c| c.heading.clone());
                to.columns = fields.iter().map(|field| report::ReportColumn { field: field.clone(), heading: heading(field) }).collect();
            }
        }
    }

    /// `page` with `kept` of the list's choices put on it.
    pub fn on(&self, kept: &[Aspect], page: &Choices<C>, usual: &Choices<C>) -> Choices<C> {
        let mut after = page.clone();
        kept.iter().for_each(|a| self.put(*a, &mut after, usual));
        after
    }

    /// Which choices of `page` are not the list's.
    pub fn differs(&self, page: &Choices<C>, usual: &Choices<C>) -> Vec<Aspect> {
        Aspect::ALL.into_iter().filter(|a| self.on(&[*a], page, usual) != *page).collect()
    }
}

/// The columns of a list, each with the name it is shown by: the one the project gives its field, else its header in the
/// language shown.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ColumnNames {
    /// Those to choose from: one for a name.
    offered: Vec<(ColumnWord, String)>,
    /// Every one that has a name.
    all: Vec<(ColumnWord, String)>,
}

impl ColumnNames {
    /// Those of the list whose columns are `C`, which has `chosen`.
    pub fn of<C: ListColumn + ReportColumn>(names: &Names, chosen: &[C]) -> ColumnNames {
        let named = |c: &C| ecad_electrical::user_fields::has_column(*c, names);
        let name = |c: C| c.field().and_then(|f| names.get(&f).cloned()).unwrap_or_else(|| crate::text::label(c.header()).to_string());
        let words = |c: C| (ColumnWord::of(c), name(c));
        ColumnNames {
            offered: ecad_electrical::user_fields::offered(names, chosen).into_iter().map(words).collect(),
            all: C::ALL.iter().copied().filter(named).map(words).collect(),
        }
    }

    /// The columns to choose from, in the list's order.
    pub fn offered(&self) -> &[(ColumnWord, String)] {
        &self.offered
    }

    /// The name of `c`; of none, that it is any column.
    pub fn name(&self, c: Option<&ColumnWord>) -> String {
        let Some(c) = c else { return crate::text::label(ANY_COLUMN).to_string() };
        self.all.iter().find(|(word, _)| word == c).map_or_else(|| c.as_str().to_string(), |(_, name)| name.clone())
    }
}

/// What `choices` say of `a`, in words.
pub fn in_words(a: Aspect, choices: &Choices<ColumnWord>, names: &ColumnNames) -> String {
    let none = || tr!("cables.editor.none").to_string();
    let joined = |words: Vec<String>| if words.is_empty() { none() } else { words.join(", ") };
    match a {
        Aspect::Search | Aspect::Filter => {
            let lines = choices.filter.iter().filter(|l| is_search(l) == (a == Aspect::Search));
            joined(lines.map(|l| crate::text::said(&filter_words(l, |c| names.name(c)))).collect())
        }
        Aspect::Sort => {
            let one = |s: &SortLine<ColumnWord>| match (names.name(Some(&s.field)), s.descending) {
                (column, false) => column,
                (column, true) => tr!("reports.to_page.reversed", column = column),
            };
            joined(choices.sort.iter().map(one).collect())
        }
        Aspect::Group => choices.group.as_ref().map_or_else(none, |g| match (names.name(Some(&g.field)), g.new_sheet) {
            (column, false) => column,
            (column, true) => tr!("reports.to_page.new_sheet_each", column = column),
        }),
        Aspect::Columns => {
            let name = |c: &report::ReportColumn<ColumnWord>| c.heading.as_ref().map_or_else(|| names.name(Some(&c.field)), ToString::to_string);
            joined(choices.columns.iter().map(name).collect())
        }
    }
}

/// A page that shows a list, and the choices it has.
#[derive(Debug, Clone, PartialEq)]
pub struct ListPage<C> {
    pub page: PageId,
    pub number: String,
    pub title: String,
    pub choices: Choices<C>,
    /// It is of the whole project, not of a location or between cabinets.
    pub whole: bool,
    /// What the ready-made list of its place has.
    pub usual: Choices<C>,
}

/// The pages that show one list, in the order of the book, and the ready-made list's choices.
#[derive(Debug, Clone, PartialEq)]
pub struct Pages<C> {
    pub pages: Vec<ListPage<C>>,
    /// What a page of the list has with nothing chosen: of the project or a location, and between cabinets.
    pub usual: Option<[Choices<C>; 2]>,
    /// The ready-made report of the list, once read.
    ready_made: Option<ReportId>,
    seen: Option<(u64, u64)>,
}

impl<C> Default for Pages<C> {
    fn default() -> Self {
        Pages { pages: Vec::new(), usual: None, ready_made: None, seen: None }
    }
}

impl<C: Clone + PartialEq> Pages<C> {
    /// Whether a page shows the list.
    pub fn any(&self) -> bool {
        !self.pages.is_empty()
    }

    /// The page nearest to `now`, and which of its choices differ; those `counts` leaves out do not count.
    pub fn nearest(&self, now: &OnScreen<C>, counts: impl Fn(&Aspect) -> bool) -> Option<(&ListPage<C>, Vec<Aspect>)> {
        let how = |p: &ListPage<C>| now.differs(&p.choices, &p.usual).into_iter().filter(|a| counts(a)).collect::<Vec<_>>();
        self.pages.iter().map(|p| (p, how(p))).min_by_key(|(_, how)| how.len())
    }
}

impl<C: ListColumn> Pages<C> {
    /// Read the pages that show the list, when the project changed since (`at`: which project, and its change count).
    pub fn sync(&mut self, at: (u64, u64), doc: &Document) {
        self.sync_of(at, doc, C::READY_MADE, |_| true);
    }

    /// The same of the list whose ready-made report is `id`: of the pages of such lists, those whose choices are `its`.
    pub fn sync_of(&mut self, at: (u64, u64), doc: &Document, id: ReportId, its: impl Fn(&Choices<C>) -> bool) {
        if self.seen == Some(at) {
            return;
        }
        self.seen = Some(at);
        let ready_made = |id| report::report(doc, id).and_then(|r| C::choices(&r.lists).cloned());
        self.usual = ready_made(id).map(|usual| [usual.clone(), ready_made(report::BETWEEN_CABINETS).unwrap_or(usual)]);
        self.ready_made = Some(id);
        self.pages.clear();
        let Some([usual, between]) = &self.usual else { return };
        if !doc.pages().values().any(|p| p.kind.report().is_some()) {
            return;
        }
        let book = ecad_model::document::book::Book::of(doc);
        for page in &book.order {
            let Some(p) = doc.pages().get(page) else { continue };
            let Some(r) = p.kind.report().and_then(|id| report::report(doc, id)) else { continue };
            let Some(choices) = C::choices(&r.lists).filter(|c| its(c)) else { continue };
            self.pages.push(ListPage {
                page: *page,
                number: book.number(doc, *page),
                title: p.title.to_string(),
                choices: choices.clone(),
                whole: r.place == Place::Project,
                usual: if r.place == Place::BetweenCabinets { between.clone() } else { usual.clone() },
            });
        }
    }

    /// The same pages, each column by its word.
    fn words(&self) -> Pages<ColumnWord> {
        let page = |p: &ListPage<C>| ListPage {
            page: p.page,
            number: p.number.clone(),
            title: p.title.clone(),
            choices: p.choices.words(),
            whole: p.whole,
            usual: p.usual.words(),
        };
        Pages {
            pages: self.pages.iter().map(page).collect(),
            usual: self.usual.as_ref().map(|u| u.each_ref().map(Choices::words)),
            ready_made: self.ready_made,
            seen: self.seen,
        }
    }
}

/// The places a report can be of, each with its words: the whole project, each location and, where `between`, between
/// cabinets.
pub fn places(doc: &Document, between: bool) -> Vec<(PlaceParam, String)> {
    use ecad_electrical::locations::designations::{Aspect as Tree, entries};
    let mut out = vec![(PlaceParam::Project, tr!("printed.whole_project").to_string())];
    out.extend(entries(doc, Tree::Location).into_iter().map(|e| (PlaceParam::Location(e.key), e.designation)));
    if between {
        out.push((PlaceParam::BetweenCabinets, tr!("printed.wires_between_cabinets").to_string()));
    }
    out
}

/// What `report` is told of `after`: only the choices in `said`.
pub fn params(said: &[Aspect], after: Choices<ColumnWord>) -> ReportParams {
    let is = |a| said.contains(&a);
    ReportParams {
        columns: is(Aspect::Columns).then_some(after.columns),
        filter: (is(Aspect::Search) || is(Aspect::Filter)).then_some(after.filter),
        sort: is(Aspect::Sort).then_some(after.sort),
        no_group: is(Aspect::Group) && after.group.is_none(),
        group: after.group.filter(|_| is(Aspect::Group)),
        ..Default::default()
    }
}

/// The box: what is chosen now, each with a tick to keep it, and the place of a new page or the page to update.
#[derive(Debug, Clone, PartialEq)]
pub struct ToPage {
    /// The page is updated; else a new one is added.
    pub update: bool,
    pub now: OnScreen<ColumnWord>,
    /// What no page can show, in words.
    pub left_out: Vec<String>,
    pub pages: Pages<ColumnWord>,
    /// The ready-made report of the list.
    pub ready_made: ReportId,
    /// The page to update: its place among [`Pages::pages`].
    pub page: usize,
    pub places: Vec<(PlaceParam, String)>,
    pub place: usize,
    /// The choices not kept.
    pub off: Vec<Aspect>,
    pub names: ColumnNames,
    pub error: Option<String>,
    pub read_only: bool,
}

/// What the box asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Out {
    Go,
    Cancel,
}

impl ToPage {
    fn place(&self) -> PlaceParam {
        self.places.get(self.place).map_or(PlaceParam::Project, |(p, _)| p.clone())
    }

    /// The choices of the page as it is, or of a new one with nothing chosen, and the ready-made list's.
    fn start(&self) -> Option<(&Choices<ColumnWord>, &Choices<ColumnWord>)> {
        if self.update {
            return self.pages.pages.get(self.page).map(|p| (&p.choices, &p.usual));
        }
        let usual = self.pages.usual.as_ref()?.get(usize::from(self.place() == PlaceParam::BetweenCabinets))?;
        Some((usual, usual))
    }

    /// A line for each choice that would change the page: the choice, and what the page then has.
    pub fn lines(&self) -> Vec<(Aspect, String)> {
        let Some((page, usual)) = self.start() else { return Vec::new() };
        let kept: Vec<Aspect> = Aspect::ALL.into_iter().filter(|a| !self.off.contains(a)).collect();
        let words = |a: Aspect| {
            let after = self.now.on(&[a], &self.now.on(&kept, page, usual), usual);
            match a {
                Aspect::Search | Aspect::Filter if after.filter.is_empty() => {
                    let whole = self.pages.pages.get(self.page).is_none_or(|p| p.whole);
                    if whole { tr!("reports.to_page.none_shows_all") } else { tr!("reports.to_page.none_shows_all_there") }.to_string()
                }
                Aspect::Search if after.filter.iter().all(|l| !is_search(l)) => tr!("reports.to_page.none_filter_stays").to_string(),
                Aspect::Filter if after.filter.iter().all(is_search) => tr!("reports.to_page.none_search_stays").to_string(),
                Aspect::Sort if self.now.sort.is_none() => tr!("reports.to_page.none_sorted_by", columns = in_words(a, &after, &self.names)),
                Aspect::Group if after.group.is_none() => tr!("reports.to_page.none_no_headings").to_string(),
                _ => in_words(a, &after, &self.names),
            }
        };
        self.now.differs(page, usual).into_iter().map(|a| (a, words(a))).collect()
    }

    /// What `report` is told: the choices kept.
    fn params(&self) -> ReportParams {
        let kept: Vec<Aspect> = self.lines().into_iter().map(|(a, _)| a).filter(|a| !self.off.contains(a)).collect();
        self.start().map(|(page, usual)| params(&kept, self.now.on(&kept, page, usual))).unwrap_or_default()
    }

    fn show(&mut self, ctx: &egui::Context) -> Option<Out> {
        let lines = self.lines();
        let kept = lines.iter().any(|(a, _)| !self.off.contains(a));
        let blocked = if self.read_only {
            Some(tr!("inspector.checks_tab.the_project_is_read_only"))
        } else if self.update && !kept {
            Some(tr!("reports.to_page.nothing_to_change"))
        } else {
            None
        };
        let (title, go) = if self.update {
            (tr!("reports.to_page.update_page"), tr!("history.merge_dialog.update"))
        } else {
            (tr!("pages.add_page.add_to_project"), tr!("plc.slot_editor.add"))
        };
        let shown = Dialog::new(egui::Id::unique(DIALOG_ID), title, DIALOG_ID).small().show(
            ctx,
            |ui| self.body(ui, &lines),
            |ui| {
                let go = action(ui, go, Kind::Primary, GO, blocked).clicked();
                (go, action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, CANCEL, None).clicked())
            },
        );
        match shown.footer {
            (true, _) => Some(Out::Go),
            (_, cancel) => (cancel || shown.closed).then_some(Out::Cancel),
        }
    }

    fn body(&mut self, ui: &mut egui::Ui, lines: &[(Aspect, String)]) {
        if self.update {
            let pages: Vec<String> = self.pages.pages.iter().map(|p| format!("{} {}", p.number, p.title)).collect();
            prim::property_row(ui, tr!("cables.detail.page"), |ui| match pages.as_slice() {
                [one] => drop(prim::body(ui, one, false)),
                _ => {
                    let pages: Vec<&str> = pages.iter().map(String::as_str).collect();
                    Select::new(&mut self.page, &pages, tr!("cables.detail.page")).author_id(PAGE).width(FIELD_WIDTH).show(ui);
                }
            });
        } else {
            let places: Vec<&str> = self.places.iter().map(|(_, words)| words.as_str()).collect();
            prim::property_row(ui, tr!("inspector.layout_tab.where"), |ui| {
                Select::new(&mut self.place, &places, tr!("inspector.layout_tab.where")).author_id(PLACE).width(FIELD_WIDTH).show(ui);
            });
        }
        if lines.is_empty() {
            let as_it_is = if self.update { tr!("reports.to_page.shows_this_already") } else { tr!("reports.to_page.shows_all") };
            prim::body(ui, as_it_is, true);
        } else {
            prim::body(ui, tr!("reports.to_page.keep_on_the_page"), true);
        }
        for (a, words) in lines {
            let mut on = !self.off.contains(a);
            let tick = prim::Checkbox::new(&mut on, &tr!("reports.to_page.line", choice = a.title().to_string(), words = words.clone())).show(ui);
            prim::author_id(&tick, a.tick());
            if tick.changed() {
                self.off.retain(|x| x != a);
                if !on {
                    self.off.push(*a);
                }
            }
        }
        for l in &self.left_out {
            prim::note(ui, l, Tone::Neutral);
        }
        if let Some(e) = &self.error {
            prim::note(ui, e, Tone::Error);
        }
    }
}

/// What was asked of the box, whichever list it is of.
pub struct Asked {
    update: bool,
    places: Vec<(PlaceParam, String)>,
    read_only: bool,
}

impl Asked {
    /// The box of the list whose columns are `C`: `now` is chosen on it, and `pages` show it.
    pub(crate) fn dialog<C: ListColumn + ReportColumn>(self, pages: &Pages<C>, now: &OnScreen<C>, left_out: Vec<String>, names: &Names) -> ToPage {
        let nearest = pages.nearest(now, |_| true).map(|(p, _)| p.page);
        ToPage {
            update: self.update,
            now: now.words(),
            left_out,
            ready_made: pages.ready_made.unwrap_or(C::READY_MADE),
            page: pages.pages.iter().position(|p| Some(p.page) == nearest).unwrap_or(0),
            pages: pages.words(),
            places: self.places,
            place: 0,
            off: Vec::new(),
            names: ColumnNames::of::<C>(names, &[]),
            error: None,
            read_only: self.read_only,
        }
    }
}

/// What the list's head has for its page: whether a page shows the list, and the note that one shows other choices.
#[derive(Debug, Clone)]
pub struct Head {
    update: bool,
    note: Option<(PageId, String)>,
    writable: bool,
}

/// What was clicked in a list's head.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HeadClick {
    ToPage { update: bool },
    Page(PageId),
}

impl Head {
    pub(crate) fn of<C: Clone + PartialEq>(pages: &Pages<C>, differs: Option<(&ListPage<C>, Vec<Aspect>)>, writable: bool) -> Head {
        let note = differs.map(|(p, how)| {
            let what = how.iter().map(|a| a.title().to_lowercase()).collect::<Vec<_>>().join(", ");
            (p.page, tr!("reports.to_page.page_shows_a_different", number = p.number.clone(), what = what))
        });
        Head { update: pages.any(), note, writable }
    }

    /// The button that puts the list on a page, and the note, whose link opens that page.
    pub(crate) fn show(&self, ui: &mut egui::Ui) -> Option<HeadClick> {
        let words = if self.update { tr!("reports.to_page.update_page_box") } else { tr!("reports.to_page.add_to_project_box") };
        let push = ui.add_enabled(self.writable, prim::Button::new(words).small());
        prim::author_id(&push, PUSH);
        let mut clicked = push.clicked().then_some(HeadClick::ToPage { update: self.update });
        if let Some((page, words)) = &self.note {
            let small = egui::RichText::new(words).size(ecad_widgets::tokens::ui_type::SMALL.size);
            let link = ui.link(small).on_hover_text(tr!("reports.to_page.opens_the_page"));
            prim::author_id(&link, NOTE);
            if link.clicked() {
                clicked = Some(HeadClick::Page(*page));
            }
        }
        clicked
    }
}

/// A list with an Add to project of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Whose {
    Wires,
    Cables,
    Devices,
    /// A list that is read only.
    Plain(ListsView),
    /// The parts list or the purchase list, whichever is shown.
    Parts,
}

impl Whose {
    /// The list `shown`, when it is one of them.
    pub(crate) fn of(shown: ListsView) -> Option<Whose> {
        match shown {
            ListsView::Wires => Some(Whose::Wires),
            ListsView::Cables => Some(Whose::Cables),
            ListsView::Devices => Some(Whose::Devices),
            ListsView::Connectors | ListsView::TerminalList | ListsView::IoList => Some(Whose::Plain(shown)),
            ListsView::Reports | ListsView::PurchaseList => Some(Whose::Parts),
            _ => None,
        }
    }
}

impl App {
    /// Add to project, or Update page (`update`), from the list shown. With nothing chosen a new page is
    /// added at once.
    pub fn open_to_page(&mut self, update: bool) {
        let read_only = !self.project_writable();
        let Some(p) = self.project.clone() else { return };
        let Some(whose) = Whose::of(self.shell.lists) else { return };
        let read = p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            // The place is asked for a new page alone.
            let places = if update {
                Vec::new()
            } else {
                let between = whose == Whose::Wires && p.derived().reports(doc).offered(doc).iter().any(|(id, _)| *id == report::BETWEEN_CABINETS);
                places(doc, between)
            };
            (places, p.derived().reports(doc).field_names().clone())
        });
        let (Ok((places, names)), Some(r)) = (read, self.dialogs.reports.as_ref()) else { return };
        let of = Asked { update, places, read_only };
        let d = match whose {
            Whose::Cables => of.dialog(&r.cables.pages, &r.cables.chosen(), r.cables.left_out(), &names),
            Whose::Devices => {
                let l = &self.panel.devices;
                of.dialog(&l.pages, &l.chosen(), l.left_out(), &names)
            }
            Whose::Plain(v) => match r.plain(v) {
                Some(l) => l.dialog(of, &names),
                None => return,
            },
            Whose::Wires => of.dialog(&r.wires.pages, &r.wires.chosen(), r.wires.left_out(), &names),
            Whose::Parts => of.dialog(r.list.parts.pages(), &r.list.parts.chosen(), Vec::new(), &names),
        };
        let at_once = !update && !read_only && d.lines().is_empty() && d.left_out.is_empty();
        self.dialogs.to_page = Some(d);
        if at_once {
            self.run_to_page();
        }
    }

    /// The box each frame, and what its buttons do.
    pub(crate) fn show_to_page(&mut self, ctx: &egui::Context) {
        match self.dialogs.to_page.as_mut().and_then(|d| d.show(ctx)) {
            Some(Out::Go) => self.run_to_page(),
            Some(Out::Cancel) => self.dialogs.to_page = None,
            None => {}
        }
    }

    /// Run the box's command: one step to undo.
    fn run_to_page(&mut self) {
        let Some(d) = self.dialogs.to_page.clone() else { return };
        let mut params = d.params();
        let done = if d.update {
            params.page = d.pages.pages.get(d.page).map(|p| p.page);
            self.call::<Report>(params).map(|_| ())
        } else {
            let plain = params == ReportParams::default();
            let place = d.place();
            // A page of a list as it is shipped shows the ready-made report; any other has one of its own.
            let ready_made = match (&place, plain) {
                (PlaceParam::Project, true) => Some(d.ready_made),
                (PlaceParam::BetweenCabinets, true) => Some(report::BETWEEN_CABINETS),
                _ => None,
            };
            params.place = Some(place);
            // A new report starts as the wire list when it is not said what of.
            params.copy = (d.ready_made != report::WIRE_LIST).then(|| d.ready_made.hex());
            let new = match ready_made {
                Some(id) => NewpageParams { report: Some(id.hex()), ..Default::default() },
                None => NewpageParams { new_report: Some(params), ..Default::default() },
            };
            self.call::<Newpage>(new).map(|made| {
                let title = self.read_doc(|doc| doc.pages().get(&made.page).map(|p| p.title.to_string())).flatten().unwrap_or_default();
                self.cad.session.echo(tr!("shell.new_page.added_page_number_name", number = made.number, name = title));
            })
        };
        match done {
            Ok(()) => {
                self.dialogs.to_page = None;
                self.refresh_panel();
            }
            Err(e) => {
                self.cad.session.echo(e.to_string());
                if let Some(d) = self.dialogs.to_page.as_mut() {
                    d.error = Some(e.to_string());
                }
            }
        }
    }

    /// What the head of list `whose` has for its page.
    pub(crate) fn page_head(&mut self, whose: Whose) -> Option<Head> {
        let writable = self.project_writable();
        let r = self.dialogs.reports.as_ref()?;
        Some(match whose {
            Whose::Cables => Head::of(&r.cables.pages, r.cables.differs(), writable),
            Whose::Devices => Head::of(&self.panel.devices.pages, self.panel.devices.differs(), writable),
            Whose::Plain(v) => r.plain(v)?.head(writable),
            Whose::Wires => Head::of(&r.wires.pages, r.wires.differs(), writable),
            Whose::Parts => Head::of(r.list.parts.pages(), r.list.parts.differs(), writable),
        })
    }

    /// Do what was clicked in a list's head.
    pub(crate) fn page_head_clicked(&mut self, click: HeadClick) {
        match click {
            HeadClick::ToPage { update } => self.open_to_page(update),
            HeadClick::Page(page) => {
                self.show_pages();
                if let Err(e) = self.show_page(page) {
                    self.cad.session.echo(e.to_string());
                }
            }
        }
    }
}
