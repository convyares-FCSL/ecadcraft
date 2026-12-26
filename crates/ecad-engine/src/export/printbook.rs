//! Print Book: every page in scope, generated pages included, as one PDF, written by
//! [`super::pdf`].
//!
//! # Semantics
//! - The pages in scope are resolved in book order ([`resolve`]): all pages, a folder (with its
//!   subfolders) or a page list (`100, 105-110`; a range runs in book order).
//! - Each page is projected as the page window draws it (frame, title block, derived texts, cable
//!   views, generated content), on a **scratch** drawing that no session owns, each sheet placed
//!   to the right of the one before. Each volume is then written once, from its
//!   sheets' windows, papers and directions.
//! - Paper: the smallest ISO A size a sheet fits; a sheet that is not exactly that size is printed
//!   fitted and said so. More than [`MAX_SHEETS`] sheets are written as volumes `name.pdf`,
//!   `name-2.pdf`, … breaking between pages where possible.
//! - Printing is a one-off on request: it reads the project (a full build is allowed here) and
//!   records nothing.
//!
//! Excluded: printing to a physical printer, A4 and portrait sheets.

use crate::ProjectError;
use std::collections::{BTreeMap, BTreeSet};

use ecad_canvas::doc::{Drawing, EntityStore, PictureFiles, color::Color};
use ecad_canvas::geom::{Mat3, Vec2};
use ecad_model::document::book::{self, Book};
use ecad_model::{CableId, Document, FolderId, PageId, Pt};

use super::links::{Link, References};
use crate::project::{HandleMap, base_drawing, project_page_framed};
use ecad_electrical::reports::kept::ReportModels;
use ecad_electrical::terminal_strips::pages::{PE_LAYER, PE_SECOND_LAYER};

/// Most sheets in one PDF; more go in further files.
pub(crate) const MAX_SHEETS: usize = 256;
/// Gap between pages on the scratch drawing, in millimetres.
const GAP: f64 = 50.0;

/// What to print.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    All,
    Folder(FolderId),
    /// Page numbers and ranges, comma-separated; a report's sheet is a page with its own number (`401`).
    Pages(String),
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
pub fn resolve_with(doc: &Document, scope: &Scope, reports: Option<&ReportModels>) -> Result<Resolved, ProjectError> {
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
        Scope::Pages(text) => {
            // Every sheet of the book, in book order: (page, sheet, number).
            let all: Vec<(PageId, usize, String)> = b
                .order
                .iter()
                .flat_map(|p| {
                    let numbers = ecad_electrical::pages::generated::sheet_numbers(doc, &b, *p, reports);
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

/// The ISO A papers, smallest first: name, long side and short side in millimetres.
const PAPERS: [(&str, f64, f64); 5] = [("A4", 297.0, 210.0), ("A3", 420.0, 297.0), ("A2", 594.0, 420.0), ("A1", 841.0, 594.0), ("A0", 1189.0, 841.0)];

/// The long and short side of paper `name`, in millimetres; none for a name [`paper_for`] does not give.
pub(crate) fn paper_mm(name: &str) -> (f64, f64) {
    PAPERS.iter().find(|p| p.0 == name).map_or((0.0, 0.0), |p| (p.1, p.2))
}

/// The ISO A paper a `w` x `h` mm sheet prints on, whether it fits exactly, and landscape.
pub(crate) fn paper_for(w: f64, h: f64) -> (&'static str, bool, bool) {
    let (long, short) = (w.max(h), w.min(h));
    for (name, l, s) in PAPERS {
        if long <= l + 0.5 && short <= s + 0.5 {
            let exact = (long - l).abs() <= 0.5 && (short - s).abs() <= 0.5;
            return (name, exact, w >= h);
        }
    }
    ("A0", false, w >= h)
}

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
    /// Its page number (a report's further sheet its own: `401`) and its page's title.
    pub number: String,
    pub title: String,
    /// The folders it is in, the outermost first.
    pub folders: Vec<(FolderId, String)>,
    /// What is clickable on it.
    pub links: Vec<Link>,
}

/// The scratch drawing of `pages` and its sheets, in book order.
///
/// # Errors
/// A page that cannot be projected.
pub fn build(
    doc: &Document, pages: &[PageId], fan: &BTreeSet<CableId>, tol: f64, reports: Option<&ReportModels>,
) -> Result<(Drawing, Vec<Sheet>), ProjectError> {
    build_pending(doc, pages, fan, tol, reports, false)
}

/// [`build`] with the project's pending flag: the title blocks and the cover
/// show the pending marker.
///
/// # Errors
/// A page that cannot be projected.
pub fn build_pending(
    doc: &Document, pages: &[PageId], fan: &BTreeSet<CableId>, tol: f64, reports: Option<&ReportModels>, pending: bool,
) -> Result<(Drawing, Vec<Sheet>), ProjectError> {
    build_in(doc, pages, fan, tol, reports, pending, false)
}

/// [`build_pending`] for a print in `colour` (`print.colour`): wires print in
/// their colours (the paper sheet's), a two-colour wire with the second colour's dashes over the
/// first, and everything else in ink, as the "Prints" column of the print table says (cable, provisional
/// text and jumper bars in ink). Without `colour` (mono) the wires are ink and their dashes
/// are left out; the colour code is in the wire label.
///
/// # Errors
/// A page that cannot be projected.
pub fn build_in(
    doc: &Document, pages: &[PageId], fan: &BTreeSet<CableId>, tol: f64, reports: Option<&ReportModels>, pending: bool, colour: bool,
) -> Result<(Drawing, Vec<Sheet>), ProjectError> {
    build_with(doc, pages, &PictureFiles::new(), fan, tol, reports, Options { mono: !colour, pending, ..Options::default() })
}

/// [`build_in`] with the files of the images on the pages ([`crate::Project::images_for`]); without them an image prints
/// as a lost one.
#[allow(clippy::too_many_arguments)]
fn build_with(
    doc: &Document, pages: &[PageId], images: &PictureFiles, fan: &BTreeSet<CableId>, tol: f64, reports: Option<&ReportModels>, o: Options,
) -> Result<(Drawing, Vec<Sheet>), ProjectError> {
    let mut scratch = base_drawing();
    // The scratch drawing carries ECAD's text styles (Standard, ECAD-BOLD).
    crate::styles::draw::install(&mut scratch, doc);
    crate::locations::draw::add_linetype(&mut scratch);
    let mut store = EntityStore::new();
    let mut sheets = Vec::new();
    let book = Book::of(doc);
    let mut references = References::new(doc);
    let mut x = 0.0;
    for page in pages {
        let parts = crate::pages::generated::parts_of_pending(doc, *page, reports, o.pending);
        let (d, map) = printed_page(doc, *page, images, fan, tol, &parts, reports, !o.mono, o.wire_order)?;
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
        for e in d.model.iter() {
            let mut e = (**e).clone();
            e.kind.transform(&m);
            e.handle = scratch.new_handle();
            store.push(e);
        }
        let windows = ecad_electrical::pages::generated::sheet_windows_of(doc, *page, reports);
        let mut links: Vec<Vec<Link>> = vec![Vec::new(); windows.len()];
        for l in references.on_page(&d, &map, &parts) {
            // The windows stand side by side: the last that starts left of it is its sheet.
            let i = windows.partition_point(|(lo, _)| lo.x <= (l.lo.x + l.hi.x) / 2.0).saturating_sub(1);
            if let Some(on) = links.get_mut(i) {
                on.push(Link { lo: Pt::new(l.lo.x + x, l.lo.y), hi: Pt::new(l.hi.x + x, l.hi.y), goes: l.goes });
            }
        }
        let number = book.number(doc, *page);
        let title = doc.pages().get(page).map(|p| p.title.to_string()).unwrap_or_default();
        let named = |id: FolderId| Some((id, doc.folders().get(&id)?.name.to_string()));
        let folders: Vec<_> = book::folder_path(doc, *page).into_iter().filter_map(named).collect();
        let mut right = x;
        for (index, ((lo, hi), links)) in windows.into_iter().zip(links).enumerate() {
            let (paper, exact, landscape) = paper_for(hi.x - lo.x, hi.y - lo.y);
            sheets.push(Sheet {
                page: *page,
                index,
                lo: Pt::new(lo.x + x, lo.y),
                hi: Pt::new(hi.x + x, hi.y),
                paper,
                landscape,
                exact,
                number: ecad_electrical::pages::generated::sheet_number(&number, index),
                title: title.clone(),
                folders: folders.clone(),
                links,
            });
            right = right.max(hi.x + x);
        }
        x = right + GAP;
    }
    scratch.model = store;
    Ok((scratch, sheets))
}

/// `page` projected on its own drawing as it prints, with what each of its objects is, with the sheet frame's `parts`: wire colours
/// for the paper sheet, then the print's colour rule on every entity. In `colour`, wire colours
/// and style colours stay and everything else is ink; in mono everything is ink and a two-colour
/// wire's dashes are left out. A PE position's green and yellow stripes print like wire colours (mono: the green as an ink hatch, the yellow left out). A missing value of a generated table prints as a black `?` without its box either way.
/// `wire_order` prints the wire order numbers with it. Print Book places these side by side; the DXF export writes each on its own.
///
/// # Errors
/// A page that cannot be projected.
pub(crate) fn printed_page(
    doc: &Document, page: PageId, images: &PictureFiles, fan: &BTreeSet<CableId>, tol: f64, parts: &[crate::pages::frame::Part],
    reports: Option<&ReportModels>, colour: bool, wire_order: bool,
) -> Result<(Drawing, HandleMap), ProjectError> {
    // A print is on white paper: wire colours for the paper sheet.
    let base = Drawing { picture_files: images.clone(), ..base_drawing() };
    let extras = crate::project::Extras { wire_order, finished: true, ..Default::default() };
    let (mut d, map) =
        project_page_framed(doc, page, &base, &HandleMap::default(), fan, tol, parts, extras, reports, &ecad_model::palette::sheet::PAPER)?;
    let mut store = EntityStore::new();
    for e in d.model.iter() {
        // Mono leaves a two-colour wire's dashes and a PE position's yellow stripes out (ink on ink).
        let second = e.common.layer == ecad_electrical::wires::DASH_LAYER || e.common.layer == PE_SECOND_LAYER;
        if !colour && second {
            continue;
        }
        // A missing value prints as a black `?`, without its on-screen box, in either colour mode.
        let Some(mut e) = crate::pages::preview::as_output(e) else { continue };
        // Colour: everything but the wire colours prints in ink. Mono: the wires print in ink.
        // A style's colour (text, location box, frame; set as a true colour by
        // the projection) prints like a wire colour: in a colour print only.
        // A PE position's green and yellow are conductor colours too.
        let wire_colour = second || e.common.layer == PE_LAYER || map.is_coloured(e.handle) || matches!(e.common.color, Color::True(_));
        if !(colour && wire_colour) {
            e.common.color = Color::Index(7);
        }
        store.push(e);
    }
    d.model = store;
    Ok((d, map))
}

/// Volumes of at most [`MAX_SHEETS`] sheets, breaking between pages where possible.
pub(crate) fn volumes(sheets: &[Sheet]) -> Vec<&[Sheet]> {
    let mut out = Vec::new();
    let mut start = 0;
    while start < sheets.len() {
        let end = (start + MAX_SHEETS).min(sheets.len());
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// Black on white (`monochrome.ctb`), else as on screen.
    pub mono: bool,
    pub lineweights: bool,
    /// The drawing changed since the newest issue, so the title
    /// blocks and cover show the pending marker and the notes say so.
    pub pending: bool,
    /// Sheet text semi-bold as on screen, or in its family's regular face.
    pub text_weight: crate::styles::draw::TextWeight,
    /// The pages show Wire order, so the sheets do.
    pub wire_order: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { mono: true, lineweights: true, pending: false, text_weight: crate::styles::draw::TextWeight::Semibold, wire_order: false }
    }
}

/// PDF bytes of `sheets` of `scratch`.
///
/// # Errors
/// The PDF writer's error, in words.
pub fn plot(scratch: &Drawing, sheets: &[Sheet], o: Options) -> Result<Vec<u8>, ProjectError> {
    super::pdf::write(scratch, sheets, super::pdf::Look { mono: o.mono, lineweights: o.lineweights, compress: true })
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
pub(crate) fn base64(bytes: &[u8]) -> String {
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
    reports: Option<&ReportModels>, o: Options, path: Option<&str>, progress: &mut dyn FnMut(usize, usize) -> bool,
) -> Result<Printed, ProjectError> {
    if pages.is_empty() {
        return Err(ProjectError::refused("No page matches."));
    }
    // A headless print draws in the sheet font too (a no-op once installed).
    crate::styles::draw::register_sheet_font();
    let (mut scratch, mut sheets) = build_with(doc, pages, images, fan, tol, reports, o)?;
    sheets.retain(|s| only.get(&s.page).is_none_or(|k| k.contains(&s.index)));
    if o.text_weight == crate::styles::draw::TextWeight::Regular {
        crate::styles::draw::plain_text(&mut scratch, doc);
    }
    let mut done = Printed { sheets: sheets.len(), ..Printed::default() };
    // Nobody prints a pending book by mistake.
    done.notes.extend(ecad_electrical::releases::revisions::pending_note(doc, o.pending));
    let generated: BTreeSet<PageId> = pages.iter().copied().filter(|p| ecad_electrical::pages::generated::kind_of(doc, *p).is_some()).collect();
    done.generated = sheets.iter().filter(|s| generated.contains(&s.page)).count();
    done.flagged = ecad_electrical::pages::generated::flagged(doc, &generated, reports);
    let mut noted = BTreeSet::new();
    for s in sheets.iter().filter(|s| !s.exact) {
        if noted.insert(s.page) {
            let spec = ecad_model::document::sheet::sheet_of(doc, s.page);
            done.notes.push(format!("Page {} ({} x {}) is printed fitted on {}.", book::page_number(doc, s.page), spec.width, spec.height, s.paper));
        }
    }
    let mut written: Vec<(String, Vec<u8>, usize)> = Vec::new();
    let mut count = 0;
    for (i, vol) in volumes(&sheets).into_iter().enumerate() {
        count += vol.len();
        if !progress(count, sheets.len()) {
            return Err(ProjectError::refused("Printing stopped; nothing written."));
        }
        let bytes = plot(&scratch, vol, o)?;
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
    out.extend(ecad_electrical::releases::revisions::pending_note(doc, p.frame.pending));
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
    fn papers_are_the_smallest_iso_a_that_fits() {
        assert_eq!(paper_for(420.0, 297.0), ("A3", true, true));
        assert_eq!(paper_for(500.0, 300.0), ("A2", false, true));
        assert_eq!(paper_for(594.0, 420.0), ("A2", true, true));
    }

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
