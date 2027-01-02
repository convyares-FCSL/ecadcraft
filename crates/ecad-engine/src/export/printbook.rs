//! Print Book: every page in scope, generated pages included, as one PDF, written by
//! [`super::pdf`].
//!
//! # Semantics
//! - The pages in scope are resolved in book order ([`resolve`]): all pages, a folder (with its
//!   subfolders) or a page list (`100, 105-110`; a range runs in book order).
//! - Each page is projected as the page window draws it (frame, title block, derived texts, cable
//!   views, generated content), on a drawing of its own that no session owns, written to the file, and let go
//!   before the next: a book of any size takes the room of its largest page and of the file itself.
//! - Paper: each sheet's own size, ISO A or US, either way up. A sheet of any other size is printed fitted on the smallest
//!   ISO A paper that holds it, and said so.
//! - The whole book is one file, unless the project sets the most sheets a file holds (`print.sheets_per_file`):
//!   then it is written as volumes `name.pdf`, `name-2.pdf`, … breaking between pages where possible.
//! - Printing is a one-off on request: it reads the project (a full build is allowed here) and
//!   records nothing.
//!
//! - For a printer the sheets may go on another paper or at another scale ([`OnPaper`]), one file for each paper ([`Files`]).
//!
//! Excluded: the printer itself ([`super::print`]).

use crate::ProjectError;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use ecad_canvas::doc::color::{Color, Rgb};
use ecad_canvas::doc::{Drawing, EntityKind, EntityStore, Fill, FillPattern, Handle, PictureFiles};
use ecad_canvas::geom::{Mat3, Vec2};
use ecad_model::document::book::{self, Book};
use ecad_model::document::papers::papers;
use ecad_model::document::sheet::{paper_for, paper_mm, unit_scale};
use ecad_model::objects::output_set::{LeftOut, OutputSet, OutputSettings, PrintLayer};
use ecad_model::{CableId, Document, FolderId, OutputSetId, PageId, Pt};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::links::{Link, References};
use super::pdf::Drawn;
use crate::project::{HandleMap, base_drawing, project_page_framed};
use ecad_electrical::pages::frames::AsOf;
use ecad_electrical::pages::laid_out::ReportPages;
use ecad_electrical::terminal_strips::pages::{PE_LAYER, PE_SECOND_LAYER};

/// Gap between pages on the scratch drawing, in millimetres.
const GAP: f64 = 50.0;

/// What to print.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    All,
    Folder(FolderId),
    /// Page numbers and ranges, comma-separated; a report's sheet is a page with its own number (`401`).
    Pages(String),
    /// One page, or one of its sheets (0-based).
    Page(PageId, Option<usize>),
    /// What an output set has.
    Set(OutputSetId),
}

/// The pages a scope names, in book order, the sheets it names of a report page it does not take whole, and the
/// numbers it named that no sheet has.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Resolved {
    pub pages: Vec<PageId>,
    /// The sheets (0-based) chosen of each page printed in part; a page not here prints all its sheets.
    pub only: BTreeMap<PageId, BTreeSet<usize>>,
    pub unknown: Vec<String>,
    /// Notes on what was chosen.
    pub notes: Vec<String>,
}

impl Resolved {
    /// Whether sheet `i` of `page` is chosen.
    #[must_use]
    pub fn prints(&self, page: PageId, i: usize) -> bool {
        self.only.get(&page).is_none_or(|s| s.contains(&i))
    }
}

fn folder_pages(doc: &Document, f: FolderId, out: &mut BTreeSet<PageId>) {
    out.extend(doc.pages_in_folder(f));
    for sub in doc.subfolders(f) {
        folder_pages(doc, sub, out);
    }
}

/// The pages `scope` names, in book order.
///
/// # Errors
/// An unknown folder.
pub fn resolve(doc: &Document, scope: &Scope) -> Result<Resolved, ProjectError> {
    resolve_with(doc, scope, None)
}

/// [`resolve`] knowing the generated pages' sheets (`reports`). Every sheet is a page of the book: a number names
/// that sheet (`401`, sheet 2 of page `400`, or `400`, its first), and a range runs over the sheets in book order
/// (`400-402`).
///
/// # Errors
/// An unknown folder.
pub fn resolve_with(doc: &Document, scope: &Scope, reports: Option<&ReportPages>) -> Result<Resolved, ProjectError> {
    let b = Book::of(doc);
    match scope {
        Scope::All => Ok(Resolved { pages: b.order.clone(), ..Resolved::default() }),
        Scope::Folder(f) => {
            if !doc.folders().contains_key(f) {
                return Err(ProjectError::refused(ecad_electrical::CmdError::NotFound(ecad_model::Noun::Folder).to_string()));
            }
            let mut set = BTreeSet::new();
            folder_pages(doc, *f, &mut set);
            Ok(Resolved { pages: b.order.iter().copied().filter(|p| set.contains(p)).collect(), ..Resolved::default() })
        }
        Scope::Page(page, sheet) => {
            if !doc.pages().contains_key(page) {
                return Err(ProjectError::refused(ecad_electrical::CmdError::NotFound(ecad_model::Noun::Page).to_string()));
            }
            let only = sheet.iter().map(|s| (*page, BTreeSet::from([*s]))).collect();
            Ok(Resolved { pages: vec![*page], only, ..Resolved::default() })
        }
        Scope::Set(id) => {
            let Some(set) = doc.output_sets().get(id) else { return Err(ProjectError::refused("The output set no longer exists.")) };
            Ok(of_set(doc, b, set, reports))
        }
        Scope::Pages(text) => {
            // Every sheet of the book, in book order: (page, sheet, number).
            let all: Vec<(PageId, usize, String)> = b
                .order
                .iter()
                .flat_map(|p| {
                    let numbers = ecad_electrical::pages::generated::sheet_numbers(doc, b, *p, reports);
                    let numbers = if numbers.is_empty() { vec![b.number(doc, *p)] } else { numbers };
                    numbers.into_iter().enumerate().map(move |(i, n)| (*p, i, n))
                })
                .collect();
            let find = |n: &str| all.iter().position(|(_, _, x)| x.eq_ignore_ascii_case(n.trim()));
            let mut keep = BTreeSet::new();
            let mut unknown = Vec::new();
            for token in text.split(',').map(str::trim).filter(|t| !t.is_empty()) {
                if let Some(i) = find(token) {
                    keep.insert(i);
                    continue;
                }
                match token.split_once('-').map(|(a, z)| (find(a), find(z), a, z)) {
                    Some((Some(i), Some(j), _, _)) => keep.extend(i.min(j)..=i.max(j)),
                    Some((i, j, a, z)) => {
                        if i.is_none() {
                            unknown.push(a.trim().to_string());
                        }
                        if j.is_none() {
                            unknown.push(z.trim().to_string());
                        }
                    }
                    None => unknown.push(token.to_string()),
                }
            }
            let mut pages: Vec<PageId> = Vec::new();
            let mut chosen: BTreeMap<PageId, BTreeSet<usize>> = BTreeMap::new();
            for (page, sheet, _) in keep.into_iter().filter_map(|i| all.get(i)) {
                if pages.last() != Some(page) {
                    pages.push(*page);
                }
                chosen.entry(*page).or_default().insert(*sheet);
            }
            // A page with every sheet chosen prints whole.
            let count = |p: PageId| all.iter().filter(|(x, ..)| *x == p).count();
            let only = chosen.into_iter().filter(|(p, s)| s.len() < count(*p)).collect();
            Ok(Resolved { pages, only, unknown, notes: Vec::new() })
        }
    }
}

/// The pages `set` has, in book order, and the sheets it has of a report it does not have whole.
fn of_set(doc: &Document, b: &Book, set: &OutputSet, reports: Option<&ReportPages>) -> Resolved {
    let mut out = Resolved::default();
    for page in &b.order {
        match set.left_out.get(page) {
            None => {}
            Some(LeftOut::Page) => continue,
            Some(LeftOut::Sheets(_)) => {
                let sheets = ecad_electrical::pages::generated::sheets_of(doc, *page, reports).max(1);
                let has: BTreeSet<usize> = (0..sheets).filter(|i| set.has(*page, *i)).collect();
                if has.is_empty() {
                    continue;
                }
                out.only.insert(*page, has);
            }
        }
        out.pages.push(*page);
    }
    out
}

/// A paper a printer takes: one of [`papers`], known by its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paper(&'static str);

impl Paper {
    /// Every paper, in the order of a list.
    pub fn all() -> impl Iterator<Item = Paper> {
        papers().iter().map(|p| Paper(&p.name))
    }

    /// The paper of this name.
    pub fn named(name: &str) -> Option<Paper> {
        Paper::all().find(|p| p.0 == name)
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        self.0
    }
}

impl Serialize for Paper {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.0)
    }
}

impl<'de> Deserialize<'de> for Paper {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let name = String::deserialize(d)?;
        Paper::named(&name).ok_or_else(|| {
            let names: Vec<&str> = Paper::all().map(Paper::name).collect();
            serde::de::Error::custom(format!("unknown paper `{name}`; write one of {}", names.join(", ")))
        })
    }
}

impl JsonSchema for Paper {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Paper".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let names: Vec<&str> = Paper::all().map(Paper::name).collect();
        schemars::json_schema!({"description": "A paper a printer takes.", "type": "string", "enum": names})
    }
}

/// How large a sheet is on its paper.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scale {
    /// A millimetre of the sheet is a millimetre on paper.
    #[default]
    True,
    /// As large as the paper takes.
    Fit,
    /// So many per cent of true size.
    Percent(u16),
}

/// The paper the sheets are printed on, and how large they are on it. Each lies in the middle, the same way up as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OnPaper {
    /// One paper for all; none: each sheet's own.
    pub paper: Option<Paper>,
    pub scale: Scale,
}

/// How the sheets are shared out over files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Files {
    /// One file, or volumes where the project sets the most sheets a file holds.
    #[default]
    Volumes,
    /// One file, whatever the project says.
    One,
    /// A new file wherever the paper changes: a printer takes one paper for a job.
    ByPaper,
    /// A new file wherever the paper changes or is turned: the back of a sheet is turned the way the front is.
    ByPaperAndWay,
}

/// How much a sheet may be over its paper's edge and still be whole on it, in millimetres.
const OVER_MM: f64 = 0.5;

/// One printed sheet on the scratch drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    pub page: PageId,
    /// Which sheet of the page (0-based).
    pub index: usize,
    pub lo: Pt,
    pub hi: Pt,
    pub paper: &'static str,
    pub landscape: bool,
    pub exact: bool,
    /// Millimetres in a drawing unit.
    pub mm: f64,
    /// Millimetres on its paper for a drawing unit.
    pub scale: f64,
    /// Its page number (a report's further sheet its own: `401`) and its page's title.
    pub number: String,
    pub title: String,
    /// The folders it is in, the outermost first.
    pub folders: Vec<(FolderId, String)>,
    /// What is clickable on it.
    pub links: Vec<Link>,
    /// The words across it while it is not released: under everything else, and light in a black print too.
    pub watermark: Option<Handle>,
}

impl Sheet {
    /// Its width and height in millimetres, and its paper's the way up it is used.
    fn sizes(&self) -> [(f64, f64); 2] {
        let (long, short) = paper_mm(self.paper);
        [((self.hi.x - self.lo.x) * self.mm, (self.hi.y - self.lo.y) * self.mm), if self.landscape { (long, short) } else { (short, long) }]
    }

    /// This sheet on the paper and at the scale `to` says.
    #[must_use]
    pub fn on(mut self, to: OnPaper) -> Sheet {
        if let Some(p) = to.paper {
            self.paper = p.name();
        }
        let [(w, h), (paper_w, paper_h)] = self.sizes();
        self.scale = self.mm
            * match to.scale {
                Scale::True => 1.0,
                Scale::Fit => (paper_w / w).min(paper_h / h),
                Scale::Percent(p) => f64::from(p) / 100.0,
            };
        self
    }

    /// How large it is on its paper, true size being 100.
    #[must_use]
    pub fn percent(&self) -> f64 {
        self.scale / self.mm * 100.0
    }

    /// Whether some of it lies outside its paper.
    #[must_use]
    pub fn is_cut(&self) -> bool {
        let [(w, h), (paper_w, paper_h)] = self.sizes();
        let k = self.scale / self.mm;
        w * k > paper_w + OVER_MM || h * k > paper_h + OVER_MM
    }

    /// The paper of its own size, or its size in millimetres where no paper has it.
    #[must_use]
    pub fn own_size(&self) -> String {
        let [(w, h), _] = self.sizes();
        let (paper, exact, _) = paper_for(w, h);
        if exact { paper.to_string() } else { format!("{w:.0} x {h:.0} mm") }
    }
}

/// The sheets of `page` of `doc`, where they lie on its own drawing, without what is clickable on them.
fn sheets_of(doc: &Document, book: &Book, page: PageId, reports: Option<&ReportPages>, on: Option<OnPaper>) -> Vec<Sheet> {
    let number = book.number(doc, page);
    let title = doc.pages().get(&page).map(|p| p.title.to_string()).unwrap_or_default();
    let named = |id: FolderId| Some((id, doc.folders().get(&id)?.name.to_string()));
    let folders: Vec<_> = book::folder_path(doc, page).into_iter().filter_map(named).collect();
    let k = unit_scale(doc.settings().length_unit);
    let sheet = |(index, (lo, hi)): (usize, (Pt, Pt))| {
        let (paper, exact, landscape) = paper_for((hi.x - lo.x) / k, (hi.y - lo.y) / k);
        let s = Sheet {
            page,
            index,
            lo,
            hi,
            paper,
            landscape,
            exact,
            mm: 1.0 / k,
            scale: 1.0 / k,
            number: ecad_electrical::pages::generated::sheet_number(&number, index),
            title: title.clone(),
            folders: folders.clone(),
            links: Vec::new(),
            watermark: None,
        };
        // A sheet of its paper's size prints at its own size: a US paper is a fraction of a millimetre off whole ones.
        s.on(on.unwrap_or(OnPaper { paper: None, scale: if exact { Scale::True } else { Scale::Fit } }))
    };
    ecad_electrical::pages::generated::sheet_windows_of(doc, page, reports).into_iter().enumerate().map(sheet).collect()
}

/// The sheets of what was `resolved`, in book order, as they lie on paper `on`: nothing is drawn.
#[must_use]
pub fn sheets_on(doc: &Document, resolved: &Resolved, reports: Option<&ReportPages>, on: OnPaper) -> Vec<Sheet> {
    let book = Book::of(doc);
    let mut out: Vec<Sheet> = resolved.pages.iter().flat_map(|p| sheets_of(doc, book, *p, reports, Some(on))).collect();
    out.retain(|s| resolved.prints(s.page, s.index));
    out
}

/// The scratch drawing of `pages` and its sheets, in book order.
///
/// # Errors
/// A page that cannot be projected.
pub fn build(
    doc: &Document, pages: &[PageId], fan: &BTreeSet<CableId>, tol: f64, reports: Option<&ReportPages>,
) -> Result<(Drawing, Vec<Sheet>), ProjectError> {
    build_pending(doc, pages, fan, tol, reports, false)
}

/// [`build`] with the project's pending flag: the title blocks and the cover
/// show the pending marker.
///
/// # Errors
/// A page that cannot be projected.
pub fn build_pending(
    doc: &Document, pages: &[PageId], fan: &BTreeSet<CableId>, tol: f64, reports: Option<&ReportPages>, pending: bool,
) -> Result<(Drawing, Vec<Sheet>), ProjectError> {
    build_in(doc, pages, fan, tol, reports, pending, false)
}

/// [`build_pending`] for a print in `colour` (`print.colour`): wires print in
/// their colours (the paper sheet's), one of several colours with the others' dashes over the
/// first, and everything else in ink, as the "Prints" column of the print table says (cable, provisional
/// text and jumper bars in ink). Without `colour` (mono) the wires are ink and their dashes
/// are left out; the colour code is in the wire label.
///
/// # Errors
/// A page that cannot be projected.
pub fn build_in(
    doc: &Document, pages: &[PageId], fan: &BTreeSet<CableId>, tol: f64, reports: Option<&ReportPages>, pending: bool, colour: bool,
) -> Result<(Drawing, Vec<Sheet>), ProjectError> {
    let o = Options { mono: !colour, when: AsOf { pending, ..AsOf::default() }, ..Options::default() };
    build_with(doc, pages, &PictureFiles::new(), fan, tol, reports, o)
}

/// [`build_in`] with the files of the images on the pages ([`crate::Project::images_for`]); without them an image prints
/// as a lost one.
#[allow(clippy::too_many_arguments)]
fn build_with(
    doc: &Document, pages: &[PageId], images: &PictureFiles, fan: &BTreeSet<CableId>, tol: f64, reports: Option<&ReportPages>, o: Options,
) -> Result<(Drawing, Vec<Sheet>), ProjectError> {
    let mut press = Press::new(doc, images, fan, tol, reports, o);
    let mut scratch = base_drawing();
    // The scratch drawing carries ECAD's text styles (Standard, ECAD-BOLD).
    crate::styles::draw::install(&mut scratch, doc);
    crate::locations::draw::add_linetype(doc, &mut scratch);
    let mut store = EntityStore::new();
    let mut sheets = Vec::new();
    let mut x = 0.0;
    for page in pages {
        let (d, own) = press.page(*page)?;
        for l in &d.layers {
            if scratch.layer(&l.name).is_none() {
                scratch.layers.push(l.clone());
            }
        }
        for lt in &d.linetypes {
            if scratch.linetype(&lt.name).is_none() {
                scratch.linetypes.push(lt.clone());
            }
        }
        // The text styles of objects' own fonts (`ECAD-FONT-…`).
        for ts in &d.text_styles {
            if !scratch.text_styles.iter().any(|x| x.name.eq_ignore_ascii_case(&ts.name)) {
                scratch.text_styles.push(ts.clone());
            }
        }
        for (name, b) in d.blocks.iter() {
            scratch.blocks.entry(name.clone()).or_insert_with(|| b.clone());
        }
        let m = Mat3::translate(Vec2::new(x, 0.0));
        let mut own = own;
        for e in d.model.iter() {
            let mut e = (**e).clone();
            e.kind.transform(&m);
            let was = std::mem::replace(&mut e.handle, scratch.new_handle());
            if let Some(s) = own.iter_mut().find(|s| s.watermark == Some(was)) {
                s.watermark = Some(e.handle);
            }
            store.push(e);
        }
        let mut right = x;
        let moved = |p: Pt| Pt::new(p.x + x, p.y);
        for mut s in own {
            (s.lo, s.hi) = (moved(s.lo), moved(s.hi));
            for l in &mut s.links {
                (l.lo, l.hi) = (moved(l.lo), moved(l.hi));
            }
            right = right.max(s.hi.x);
            sheets.push(s);
        }
        x = right + GAP;
    }
    scratch.model = store;
    Ok((scratch, sheets))
}

/// Draws the pages of a document as they print, one at a time. What several pages need is worked out once.
struct Press<'a> {
    doc: &'a Document,
    images: &'a PictureFiles,
    fan: &'a BTreeSet<CableId>,
    tol: f64,
    reports: Option<&'a ReportPages>,
    o: Options,
    book: &'a Book,
    /// How many sheets the book has: the title blocks' Total.
    total: usize,
    references: References<'a>,
}

impl<'a> Press<'a> {
    fn new(
        doc: &'a Document, images: &'a PictureFiles, fan: &'a BTreeSet<CableId>, tol: f64, reports: Option<&'a ReportPages>, o: Options,
    ) -> Press<'a> {
        let total = ecad_electrical::pages::generated::book_sheets_of(doc, reports);
        Press { doc, images, fan, tol, reports, o, book: Book::of(doc), total, references: References::new(doc) }
    }

    /// [`sheets_of`] `page`.
    fn sheets(&self, page: PageId) -> Vec<Sheet> {
        sheets_of(self.doc, self.book, page, self.reports, self.o.on)
    }

    /// `page` as it prints, and its sheets.
    fn page(&mut self, page: PageId) -> Result<(Drawing, Vec<Sheet>), ProjectError> {
        let doc = self.doc;
        let parts = crate::pages::generated::printed_parts(doc, page, self.book, self.total, self.reports, self.o.when);
        let (d, map) =
            printed_page(doc, page, self.images, self.fan, self.tol, &parts, self.reports, !self.o.mono, self.o.wire_order, &self.o.without)?;
        let mut sheets = self.sheets(page);
        for (s, h) in sheets.iter_mut().zip(crate::pages::frame::watermarks(&parts, &map)) {
            s.watermark = Some(h);
        }
        for l in self.references.on_page(&d, &map, &parts) {
            // The sheets stand side by side: the last that starts left of it is its own.
            let i = sheets.partition_point(|s| s.lo.x <= (l.lo.x + l.hi.x) / 2.0).saturating_sub(1);
            if let Some(s) = sheets.get_mut(i) {
                s.links.push(l);
            }
        }
        Ok((d, sheets))
    }
}

/// `page` projected on its own drawing as it prints, with what each of its objects is, with the sheet frame's `parts`: wire colours
/// for the paper sheet, then the print's colour rule on every entity. In `colour`, wire colours
/// and style colours stay and everything else is ink; in mono everything is ink and the dashes
/// of a wire of several colours are left out. A PE position's green and yellow stripes print like wire colours (mono: the green as an ink hatch, the yellow left out). A missing value of a generated table prints as a black `?` without its box either way.
/// `wire_order` prints the wire order numbers with it; `without`: the layers left out. Print Book and the DXF export write each on its own.
///
/// # Errors
/// A page that cannot be projected.
pub(crate) fn printed_page(
    doc: &Document, page: PageId, images: &PictureFiles, fan: &BTreeSet<CableId>, tol: f64, parts: &[crate::pages::frame::Part],
    reports: Option<&ReportPages>, colour: bool, wire_order: bool, without: &BTreeSet<PrintLayer>,
) -> Result<(Drawing, HandleMap), ProjectError> {
    // A print is on white paper: wire colours for the paper sheet.
    let base = Drawing { picture_files: images.clone(), ..base_drawing() };
    let extras = crate::project::Extras { wire_order, finished: true, ..Default::default() };
    let (mut d, map) =
        project_page_framed(doc, page, &base, &HandleMap::default(), fan, tol, parts, extras, reports, &ecad_model::palette::sheet::PAPER)?;
    let watermarks = crate::pages::frame::watermarks(parts, &map);
    // In mono the logo is the one made for it, when there is one.
    let logo = if colour { None } else { ecad_electrical::images::logo(doc) };
    let black = logo.and_then(|l| Some((doc.images().get(&l.image)?, doc.images().get(&l.black?)?)));
    let mut store = EntityStore::new();
    for e in d.model.iter() {
        // Mono leaves the dashes of a wire of several colours and a PE position's yellow stripes out (ink on ink).
        let second = e.common.layer == ecad_electrical::wires::DASH_LAYER || e.common.layer == PE_SECOND_LAYER;
        if !colour && second || ecad_electrical::releases::output_sets::leaves_out(without, &e.common.layer) {
            continue;
        }
        // A missing value prints as a black `?`, without its on-screen box, in either colour mode.
        let Some(mut e) = crate::pages::preview::as_output(e) else { continue };
        // Colour: everything but the wire colours prints in ink. Mono: the wires print in ink.
        // A style's colour (text, location box, frame; set as a true colour by
        // the projection) prints like a wire colour: in a colour print only.
        // A PE position's green and yellow are conductor colours too.
        let wire_colour = second || e.common.layer == PE_LAYER || map.is_coloured(e.handle) || matches!(e.common.color, Color::True(_));
        // A watermark stays light: in ink it would hide the lines.
        if !(colour && wire_colour) && !watermarks.contains(&e.handle) {
            e.common.color = Color::Index(7);
        }
        if let EntityKind::Picture(p) = &mut e.kind
            && let Some((_, black)) = black.filter(|(logo, _)| e.common.layer == ecad_electrical::pages::frames::LAYER && p.source.key == logo.hash.0)
        {
            let at = ecad_model::Pt::new(p.center.x, p.center.y);
            let size = ecad_electrical::images::fitted(black, p.size.x, p.size.y);
            let bytes = images.get(&black.hash.0).cloned();
            *p = crate::images::draw::picture(black, bytes, at, size, ecad_model::objects::panel::QuarterTurn::R0);
        }
        // A solid fill in a colour is its grey in mono, in every file made from this drawing, so what lies on it reads.
        if !colour && let Some(Fill { pattern: FillPattern::Solid, color: Color::True(c), in_place }) = e.kind.fill() {
            let grey = (c.luma() * 255.0).round().clamp(0.0, 255.0) as u8;
            e.kind.set_fill(Some(Fill { pattern: FillPattern::Solid, color: Color::True(Rgb(grey, grey, grey)), in_place }));
        }
        store.push(e);
    }
    d.model = store;
    Ok((d, map))
}

/// `sheets` in volumes of at most `most`, breaking between pages where possible.
pub(crate) fn volumes(sheets: &[Sheet], most: usize) -> Vec<&[Sheet]> {
    let mut out = Vec::new();
    let mut start = 0;
    while start < sheets.len() {
        let end = start.saturating_add(most.max(1)).min(sheets.len());
        // Back up to a page boundary when the cut falls inside a page.
        let mut cut = end;
        if end < sheets.len() {
            while cut > start + 1 && sheets.get(cut).map(|s| s.page) == sheets.get(cut - 1).map(|s| s.page) {
                cut -= 1;
            }
            if cut == start + 1 && sheets.get(cut).map(|s| s.page) == sheets.get(start).map(|s| s.page) {
                cut = end;
            }
        }
        if let Some(v) = sheets.get(start..cut) {
            out.push(v);
        }
        start = cut;
    }
    out
}

/// Print options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// Black on white (`monochrome.ctb`), else as on screen.
    pub mono: bool,
    pub lineweights: bool,
    /// Whether the drawing changed since the newest issue, so the title blocks and cover show the pending marker and the
    /// notes say so; and the day the pages say they were printed.
    pub when: AsOf,
    /// Sheet text semi-bold as on screen, or in its family's regular face.
    pub text_weight: crate::styles::draw::TextWeight,
    /// The pages show Wire order, so the sheets do.
    pub wire_order: bool,
    /// What the pages are drawn without.
    pub without: BTreeSet<PrintLayer>,
    /// The paper and the scale of a print; none: each sheet's own paper, a size no paper has fitted on the next larger one.
    pub on: Option<OnPaper>,
    pub files: Files,
    /// In mono the pictures are grey too, for a printer that is to use no colour.
    pub grey_pictures: bool,
}

impl Options {
    /// As output set `set` prints; the day and the pending marker are the caller's.
    pub fn of_set(set: &OutputSettings) -> Options {
        Options {
            mono: set.black,
            lineweights: set.line_weights,
            when: AsOf { marks: Some(ecad_electrical::defaults::print::Marks::of_set(set)), ..AsOf::default() },
            text_weight: crate::styles::draw::TextWeight::of_regular(set.regular_text),
            wire_order: false,
            without: set.without.clone(),
            ..Options::default()
        }
    }
}

impl Default for Options {
    fn default() -> Self {
        Options {
            mono: true,
            lineweights: true,
            when: AsOf::default(),
            text_weight: crate::styles::draw::TextWeight::Semibold,
            wire_order: false,
            without: BTreeSet::new(),
            on: None,
            files: Files::Volumes,
            grey_pictures: false,
        }
    }
}

/// The file of volume `i` (0-based) of `path`: `demo.pdf`, `demo-2.pdf`, …
pub(crate) fn volume_path(path: &str, i: usize) -> String {
    if i == 0 {
        return path.to_string();
    }
    let p = std::path::Path::new(path);
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "book".into());
    let ext = p.extension().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "pdf".into());
    p.with_file_name(format!("{stem}-{}.{ext}", i + 1)).to_string_lossy().into_owned()
}

/// Base64 of `bytes` (standard alphabet, padded), as `plot` returns PDF data.
pub fn base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [chunk.first().copied().unwrap_or(0), chunk.get(1).copied().unwrap_or(0), chunk.get(2).copied().unwrap_or(0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(A.get(((n >> (18 - 6 * i)) & 63) as usize).copied().unwrap_or(b'=')));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// What a print wrote or returned.
#[derive(Debug, Clone, Default)]
pub struct Printed {
    /// (path or `None`, sheets, bytes, PDF bytes when not written).
    pub files: Vec<(Option<String>, usize, usize, Option<Vec<u8>>)>,
    /// The paper of each file's first sheet, and whether it is landscape.
    pub papers: Vec<(&'static str, bool)>,
    pub sheets: usize,
    pub generated: usize,
    pub flagged: usize,
    /// `Page 120 (500 x 300) is printed fitted on A2.`
    pub notes: Vec<String>,
}

/// Print `pages` of `doc` to `path` (or return the PDF bytes): every sheet of each page, or of a page in `only`
/// just the sheets (0-based) it lists. The images on them show from `images` ([`crate::Project::images_for`]).
///
/// # Errors
/// A projection, plot or write failure; nothing is written then.
pub fn print(
    doc: &Document, pages: &[PageId], only: &BTreeMap<PageId, BTreeSet<usize>>, images: &PictureFiles, fan: &BTreeSet<CableId>, tol: f64,
    reports: Option<&ReportPages>, o: Options, path: Option<&str>, progress: &mut dyn FnMut(usize, usize) -> bool,
) -> Result<Printed, ProjectError> {
    if pages.is_empty() {
        return Err(ProjectError::not_found("page", "No page matches."));
    }
    // A headless print draws in the sheet font too (a no-op once installed).
    crate::styles::draw::register_sheet_font();
    let mut press = Press::new(doc, images, fan, tol, reports, o.clone());
    let mut sheets: Vec<Sheet> = pages.iter().flat_map(|p| press.sheets(*p)).collect();
    sheets.retain(|s| only.get(&s.page).is_none_or(|k| k.contains(&s.index)));
    let mut done = Printed { sheets: sheets.len(), ..Printed::default() };
    // Nobody prints a pending book by mistake.
    done.notes.extend(ecad_electrical::releases::revisions::pending_note(doc, o.when.pending));
    let generated: BTreeSet<PageId> = pages.iter().copied().filter(|p| ecad_electrical::pages::generated::kind_of(doc, *p).is_some()).collect();
    done.generated = sheets.iter().filter(|s| generated.contains(&s.page)).count();
    done.flagged = ecad_electrical::pages::generated::flagged(doc, &generated, reports);
    let mut noted = BTreeSet::new();
    for s in sheets.iter().filter(|s| !s.exact && o.on.is_none()) {
        if noted.insert(s.page) {
            let spec = ecad_model::document::sheet::sheet_of(doc, s.page);
            done.notes.push(format!("Page {} ({} x {}) is printed fitted on {}.", book::page_number(doc, s.page), spec.width, spec.height, s.paper));
        }
    }
    let look = super::pdf::Look { mono: o.mono, lineweights: o.lineweights, grey_pictures: o.mono && o.grey_pictures, compress: true };
    // The page drawn last: a report that runs on into the next volume is drawn once.
    let mut last: Option<(PageId, Rc<Drawn>)> = None;
    let mut written: Vec<(String, Vec<u8>, usize)> = Vec::new();
    let mut before = 0;
    let most = ecad_electrical::defaults::print::sheets_per_file(doc).unwrap_or(usize::MAX);
    let shared_out: Vec<&[Sheet]> = match o.files {
        Files::Volumes => volumes(&sheets, most),
        Files::One => vec![&sheets],
        Files::ByPaper => sheets.chunk_by(|a, b| a.paper == b.paper).collect(),
        Files::ByPaperAndWay => sheets.chunk_by(|a, b| (a.paper, a.landscape) == (b.paper, b.landscape)).collect(),
    };
    for (i, vol) in shared_out.into_iter().enumerate() {
        done.papers.extend(vol.first().map(|s| (s.paper, s.landscape)));
        let bytes = super::pdf::write(vol, look, &mut |page, done| {
            if !progress(before + done, sheets.len()) {
                return Err(ProjectError::refused("Printing stopped; nothing written."));
            }
            if let Some((_, drawn)) = last.as_ref().filter(|(p, _)| *p == page) {
                return Ok(Rc::clone(drawn));
            }
            last = None;
            let (mut d, own) = press.page(page)?;
            if o.text_weight == crate::styles::draw::TextWeight::Regular {
                crate::styles::draw::plain_text(&mut d, doc);
            }
            let drawn = Rc::new(Drawn::new(d, own));
            last = Some((page, Rc::clone(&drawn)));
            Ok(drawn)
        })?;
        before += vol.len();
        match path {
            Some(p) => written.push((volume_path(p, i), bytes, vol.len())),
            None => done.files.push((None, vol.len(), bytes.len(), Some(bytes))),
        }
    }
    for (p, bytes, n) in written {
        write_file(&p, &bytes)?;
        done.files.push((Some(p), n, bytes.len(), None));
    }
    Ok(done)
}

/// Write `bytes` to `path` atomically (folders made as needed).
///
/// # Errors
/// The file system's error, in words.
pub fn write_file(path: &str, bytes: &[u8]) -> Result<(), ProjectError> {
    ecad_canvas::atomic_write::write_atomic_making_folders(std::path::Path::new(path), bytes)
        .map_err(|e| ProjectError::refused(format!("{path}: {e}")))
}

/// The dialog's notes for printing `scope` of `p`: a continuation sheet's number
/// chooses its whole page, and the pending-revision note. Reads only.
pub fn notes(p: &mut crate::Project, scope: &Scope) -> Vec<String> {
    p.refresh_pending();
    let doc = p.ledger.document();
    let mut out = resolve_with(doc, scope, p.derived().page_reports(doc)).map(|r| r.notes).unwrap_or_default();
    out.extend(ecad_electrical::releases::revisions::pending_note(doc, p.frame.as_of.pending));
    out
}

/// What printing `scope` of `p` would give, for the dialog's live counts: sheets, numbers that
/// match no page, `?` values on generated pages. Reads pages only (and the kept report models).
pub fn count(p: &mut crate::Project, scope: &Scope) -> (usize, Vec<String>, usize) {
    let doc = p.ledger.document();
    let Ok(r) = resolve_with(doc, scope, p.derived().page_reports(doc)) else { return (0, Vec::new(), 0) };
    let sheets = r
        .pages
        .iter()
        .map(|pg| r.only.get(pg).map_or_else(|| ecad_electrical::pages::generated::sheets_of(doc, *pg, p.derived().page_reports(doc)), BTreeSet::len))
        .sum();
    let generated: BTreeSet<PageId> = r.pages.iter().copied().filter(|pg| ecad_electrical::pages::generated::kind_of(doc, *pg).is_some()).collect();
    (sheets, r.unknown, ecad_electrical::pages::generated::flagged(doc, &generated, p.derived().page_reports(doc)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_the_standard_alphabet() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
        assert_eq!(base64(b""), "");
    }

    #[test]
    fn volume_names_count_from_two() {
        assert_eq!(volume_path("demo.pdf", 0), "demo.pdf");
        assert!(volume_path("demo.pdf", 1).ends_with("demo-2.pdf"));
    }
}
