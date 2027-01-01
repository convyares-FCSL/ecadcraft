//! The engine half of how a cable looks on a page: text measured with the
//! font the canvas draws it with ([`font_width`]), the sheet a project is shown on, coloured routes and painted marks.
//!
//! The fan, the marker and the core labels themselves are computed over the document in
//! [`ecad_electrical::cables::layout`], with [`font_width`] passed in to measure text.
//!
//! This module records nothing in the document.

use ecad_model::geometry::colour::ColourTable;
use ecad_model::{Document, ItemKind, PageId, Pt, Subject, WireId};

use ecad_electrical::cables::words::{conductor_colour_in, wire_colours};
/// The width of `text` per unit of text height in the drafting font the canvas draws text with (0
/// for anything that does not measure): multiply by the height it is drawn at.
pub fn font_width(text: &str) -> f64 {
    let w = ecad_canvas::fonts::line_width(text, 1.0, 1.0);
    if w.is_finite() && w >= 0.0 { w } else { 0.0 }
}

// ---------------------------------------------------------------- the canvas

/// The selection with every wire dash replaced by its wire's route (picking a dash picks the
/// wire), or `None` when it holds no dash.
pub fn pick_routes(p: &crate::Project, page: PageId, selection: &[ecad_canvas::doc::Handle]) -> Option<Vec<ecad_canvas::doc::Handle>> {
    let map = &p.pages.get(&page)?.map;
    if !selection.iter().any(|h| map.route_of_dash(*h).is_some()) {
        return None;
    }
    let mut out: Vec<ecad_canvas::doc::Handle> = Vec::with_capacity(selection.len());
    for h in selection {
        let h = map.route_of_dash(*h).unwrap_or(*h);
        if !out.contains(&h) {
            out.push(h);
        }
    }
    Some(out)
}

/// The commands of this module with a typed input.
pub const TYPED: &[crate::commands::input::Typed] = &[crate::commands::input::Typed::of::<Canvassheet>()];

/// The commands this module adds.
pub fn specs() -> Vec<ecad_canvas::CommandSpec> {
    vec![ecad_canvas::CommandSpec::new("canvassheet", "Canvas Sheet", crate::commands::input::typed::<Canvassheet>).noundo()]
}

/// The sheet the project is shown on (its display's `sheet`, [`crate::project::Project::display`]), for the
/// colours ECAD draws in; the open page is redrawn when it changes. Display only: nothing is
/// recorded, and each project keeps its own (a window and an agent session in one process never
/// share it).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CanvassheetParams {
    /// The sheet: `white` or `dark`.
    pub sheet: String,
}

/// `canvassheet`'s answer.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct CanvassheetReply {
    /// The sheet the project is shown on now.
    pub sheet: String,
    /// Whether the sheet changed.
    pub changed: bool,
}
impl ecad_electrical::commands::run::Reply for CanvassheetReply {}

/// `canvassheet`: the sheet the project is shown on.
pub enum Canvassheet {}
impl ecad_electrical::commands::run::Request for Canvassheet {
    const ID: &'static str = "canvassheet";
    type Params = CanvassheetParams;
    type Reply = CanvassheetReply;
}

impl crate::commands::input::Command for Canvassheet {
    fn run(params: CanvassheetParams, s: &mut ecad_canvas::Session) -> Result<CanvassheetReply, ecad_electrical::CmdError> {
        let Some(sheet) = ecad_model::palette::Sheet::named(&params.sheet) else {
            let words: Vec<&str> = ecad_model::palette::sheet::SHEETS.iter().map(|s| s.word).collect();
            return Err(ecad_electrical::CmdError::input(format!("`sheet` is one of {}, not {:?}", words.join(", "), params.sheet)));
        };
        let changed = crate::commands::in_any_page(s, |p, pg| {
            let changed = *p.display.sheet != *sheet;
            p.display.sheet = sheet;
            if changed {
                // The open page only: there is one page window, and a page is projected afresh when shown.
                p.redraw_window(pg, Some("canvassheet"));
            }
            Ok(changed)
        })?;
        Ok(CanvassheetReply { sheet: sheet.word.into(), changed })
    }
}

/// A token colour as the canvas's RGB.
pub fn rgb(c: ecad_model::palette::Color) -> ecad_canvas::doc::color::Rgb {
    ecad_canvas::doc::color::Rgb(c.r, c.g, c.b)
}

/// A wire route drawn in its colours on a page.
#[derive(Debug, Clone, PartialEq)]
pub struct ColouredRoute {
    pub conductor: WireId,
    /// The route representation.
    pub rep: ecad_model::RepresentationId,
    /// The handle the route is drawn with on the page (to leave a selected wire to the canvas).
    pub handle: Option<ecad_canvas::doc::Handle>,
    pub points: Vec<Pt>,
    pub colours: ecad_model::palette::wire::WireColors,
}

/// Most routes [`coloured_routes`] returns for one page.
pub(crate) const MAX_COLOURED_ROUTES: usize = 20_000;

/// The wire routes of `page` whose colour code is known, with their colours on `sheet`. Routes
/// not drawn (a cable in fan view hides its members) and plain black wires (ink already) are left
/// out. `map`: the page's handles when it is projected (routes it does not draw are left out).
/// Display and print only; nothing is stored.
/// `lines` and `draws`: the wires of the page's lines and the project's wire types, read once for the page.
pub fn coloured_routes(
    doc: &Document, lines: &ecad_electrical::wires::routes::LineWires<'_>, page: PageId, map: Option<&crate::project::HandleMap>,
    sheet: &ecad_model::palette::Sheet, draws: &ecad_electrical::styles::wire::WireDraws,
) -> Vec<ColouredRoute> {
    let mut out = Vec::new();
    let mut strokes = None;
    for (rep, r) in doc.representations_on(page) {
        let Subject::Route(x) = r.subject else { continue };
        if r.form != ecad_model::Form::Drawn {
            continue;
        }
        // A line is coloured as the wire it stands for.
        let Some(c) = lines.wire(x) else { continue };
        let Some(item) = r.items.first() else { continue };
        let handle = map.and_then(|m| m.item(*item));
        if map.is_some() && handle.is_none() {
            continue;
        }
        let Some(ItemKind::Primitive(prim)) = doc.items().get(item).map(|i| &i.kind) else { continue };
        let Some(points) = ecad_electrical::wires::labels::path_vertices(prim) else { continue };
        if points.len() < 2 || !points.iter().all(|q| q.x.is_finite() && q.y.is_finite()) {
            continue;
        }
        let Some(colours) = conductor_colour_in(doc, draws, c).and_then(|code| wire_colours(doc.colours(), &code, sheet)) else { continue };
        if colours.solid == sheet.ink && colours.dashes.is_none() {
            continue;
        }
        // The dashes stop where the line turns at a T.
        let points = if colours.dashes.is_some() {
            let strokes = strokes.get_or_insert_with(|| ecad_electrical::wires::tee_marks::strokes_on_page(doc, page));
            ecad_electrical::wires::tee_marks::cut_back(points, x, strokes)
        } else {
            points
        };
        out.push(ColouredRoute { conductor: c, rep, handle, points, colours });
        if out.len() >= MAX_COLOURED_ROUTES {
            break;
        }
    }
    out
}

/// Draw the slashes of `page` in the project's line for a cable instead of the stored item style. `item_handle` finds a
/// slash item's entity among `ents`.
pub(crate) fn style_slashes(
    doc: &Document, page: PageId, ents: &mut [ecad_canvas::doc::Entity], item_handle: impl Fn(ecad_model::ItemId) -> Option<ecad_canvas::doc::Handle>,
) {
    let slashes = doc.representations_on(page).filter(|(_, r)| r.form.slash().is_some());
    let handles: std::collections::BTreeSet<_> = slashes.flat_map(|(_, r)| r.items.iter().filter_map(|i| item_handle(*i))).collect();
    if handles.is_empty() {
        return;
    }
    let linetype = ecad_electrical::defaults::wires::cable_linetype(doc);
    for e in ents.iter_mut().filter(|e| handles.contains(&e.handle)) {
        e.common.linetype = linetype.into();
    }
}

/// A marker ECAD paints over the page in a shape the canvas's marks lack:
/// display only, never an entity, so it never reaches a plot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Painted {
    /// An error (an orphan cable reference): a filled disc with "!".
    Error(Pt),
    /// A warning (an open end that looks connected): a filled triangle with "!".
    Warning(Pt),
}

/// The painted markers of page drawing `uid`.
pub fn painted_marks(p: &crate::Project, uid: u64) -> Vec<Painted> {
    let Some(page) = p.page_of(uid) else { return Vec::new() };
    let Some(view) = p.pages.get(&page).filter(|v| !v.unavailable) else { return Vec::new() };
    let doc = p.ledger.document();
    let mut out: Vec<Painted> = ecad_electrical::references::cables::marks_on_page(doc, page, &crate::styles::draw::LOOK)
        .into_iter()
        .filter(|(orphan, _)| *orphan)
        .map(|(_, at)| Painted::Error(at))
        .collect();
    out.extend(view.map.looks_connected().iter().map(|at| Painted::Warning(*at)));
    out
}

/// The handles of the provisional device tags drawn on `page` (`-K?1`): painted in the
/// provisional colour with a dotted underline ("dotted means not final yet").
pub fn provisional_tag_handles(p: &crate::Project, page: PageId) -> Vec<ecad_canvas::doc::Handle> {
    let doc = p.ledger.document();
    let Some(map) = p.pages.get(&page).map(|v| &v.map) else { return Vec::new() };
    map.tag_text_handles()
        .filter(|h| {
            let Some((rep, ecad_electrical::devices::texts::TextOf::Tag)) = map.tag_text_of(*h) else { return false };
            let Some(Subject::Device(c)) = doc.representations().get(&rep).map(|r| r.subject) else { return false };
            doc.devices().get(&c).is_some_and(ecad_model::Device::is_provisional)
        })
        .collect()
}

/// A text style's colour as drawn on `sheet`: its own colour, or its colour code's
/// first colour on that sheet, as [`colour_rgb`] draws the stored value.
pub(crate) fn text_colour_rgb(
    table: &ColourTable, c: ecad_model::look::TextColour, sheet: &ecad_model::palette::Sheet,
) -> Option<ecad_canvas::doc::color::Rgb> {
    match c {
        ecad_model::look::TextColour::Rgb(r, g, b) => Some(ecad_canvas::doc::color::Rgb(r, g, b)),
        ecad_model::look::TextColour::Code(i) => ecad_electrical::cables::words::code_drawn(table, i, sheet).map(rgb),
    }
}

/// A colour field's value as drawn on `sheet`: `None` for `none` (ink) and anything unknown.
pub(crate) fn colour_rgb(table: &ColourTable, value: &str, sheet: &ecad_model::palette::Sheet) -> Option<ecad_canvas::doc::color::Rgb> {
    let t = value.trim();
    if t.eq_ignore_ascii_case("none") {
        return None;
    }
    if let Some((r, g, b)) = ecad_model::registry::styles::hex_rgb(t) {
        return Some(ecad_canvas::doc::color::Rgb(r, g, b));
    }
    let w = ecad_electrical::cables::words::wire_colours(table, &ecad_model::objects::wire::Colours::parse(t)?, sheet)?;
    Some(crate::cables::draw::rgb(w.solid))
}

#[cfg(test)]
mod tests {
    use ecad_electrical::cables::words::shorten;

    #[test]
    fn shortening_counts_characters_and_hides_controls() {
        assert_eq!(shorten("W1", 24), "W1");
        assert_eq!(shorten(&"x".repeat(25), 24), format!("{}…", "x".repeat(23)));
        assert_eq!(shorten("a\nb", 24), "a?b");
    }
}
