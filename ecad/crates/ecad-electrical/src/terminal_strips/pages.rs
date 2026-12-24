//! The graphic terminal-strip pages' kept layout data: each strip's position
//! block widths and sheet count, the pages' style and their sheets and titles. What
//! `crate::strip_page` draws from them is the engine's.
//!
//! # No update map
//! [`StripPages`] is kept in [`ReportModels`] beside the strips: per strip, its position block widths
//! and its sheet count at the project's sheet, and two indexes, `by_cable` (cables with a core on
//! the strip) and `by_far` (far devices named in a cable box). A full build takes 0.5 ms on the
//! large project, under the ~5 ms bar, so [`StripPages::update`]
//! builds it again from scratch after every commit, right after the strips' own update.
//!
//! Which strips' drawing changed (for the redraw) is still worked out from what the effects name
//! ([`Named`]): the strips the strips' update changed, every strip when the layout changed, the
//! strips of a cable changed in place (`by_cable`, box texts) and of a far device changed
//! (`by_far`). The project's `terminal_block.plan.style` sets `style_changed`.
//!
//! A page's own style (`SetProperty(Page P, terminal_block.plan.style)`) is P's own property, which
//! [`crate::pages::frames::touches`] already redraws; its sheet count reads the kept counts.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::document::effect::{Effect, Effects};
use ecad_model::document::sheet::{MARGIN_MM, SheetSpec};
use ecad_model::{CableId, DeviceId, Document, ObjectRef, Op, Page, PageId, PageKind, PageTitle};

use crate::defaults::strip_pages as entries;
use crate::language::{Language, Prints};
use crate::reports::kept::ReportModels;
use crate::terminal_strips::accessories::Acc;
use crate::terminal_strips::strip_model::{BlockRow, PlanItem, StripData, Strips};

/// Gap between the tag box and the first column.
pub const TAG_GAP_MM: f64 = 2.0;
/// Lane spacing (`ecad.strip.lane-gap`) of jumper bars and wire bridges.
pub const JUMPER_BAR_LANE_MM: f64 = 2.0;

/// The layer of a PE position's green stripes (`ecad.strip.pe`). Its colour is a conductor colour:
/// a colour print keeps it, a black or mono print draws the green stripes in ink as a hatch.
pub const PE_LAYER: &str = "ecad.strip.pe";
/// The layer of a PE position's yellow stripes, the second colour: a colour print keeps it, a black
/// or mono print leaves it out (like a two-colour wire's dashes), so the hatch stays open.
pub const PE_SECOND_LAYER: &str = "ecad.strip.pe-second";

/// The default title of a graphic page (New page ▸ Terminal strips).
pub const TITLE: &str = "Terminal strips";

/// What a page of one strip is titled, before the strip's tag: a table, a picture.
const OF_STRIP: [(Style, &str); 2] = [(Style::Table, "Terminal plan"), (Style::Graphic, "Terminal strip")];

/// The title a new page of one strip gets: its kind and the strip's tag, so two read apart in the Book.
pub fn title_of_strip(doc: &Document, strip: DeviceId, style: Style) -> Option<String> {
    let tag = crate::devices::tags::tag_shown_of(doc, strip)?;
    OF_STRIP.iter().find(|(s, _)| *s == style).map(|(_, words)| format!("{} {tag}", Language::of(doc).say(words)))
}

/// A page of one strip whose title is still the one [`title_of_strip`] gives it.
#[derive(Debug, Clone, PartialEq)]
pub struct TitledByStrip {
    page: PageId,
    strip: DeviceId,
    style: Style,
    title: PageTitle,
}

/// The pages titled by their strip; one that somebody renamed is not among them.
pub fn titled_by_strip(doc: &Document) -> Vec<TitledByStrip> {
    let mut out = Vec::new();
    for (page, p) in doc.pages() {
        let PageKind::TerminalStrip { strip } = p.kind else { continue };
        let own = |s: &Style| title_of_strip(doc, strip, *s).is_some_and(|t| t == p.title.as_str());
        if let Some(style) = [Style::Table, Style::Graphic].into_iter().find(own) {
            out.push(TitledByStrip { page: *page, strip, style, title: p.title.clone() });
        }
    }
    out
}

/// The ops that give each of `titled` ([`titled_by_strip`] before a change) the title its strip's tag makes in `doc`,
/// after it. A page the change itself renamed keeps that name; so does one whose strip has no tag any more, or a tag too
/// long for a title.
pub fn titles_followed(doc: &Document, titled: &[TitledByStrip]) -> Vec<Op> {
    let mut ops = Vec::new();
    for t in titled {
        let Some(before) = doc.pages().get(&t.page).filter(|p| p.title == t.title) else { continue };
        let Some(title) = title_of_strip(doc, t.strip, t.style).and_then(|x| PageTitle::new(&x).ok()).filter(|x| *x != t.title) else { continue };
        ops.push(Op::ModifyPage { id: t.page, before: before.clone(), after: Page { title, ..before.clone() } });
    }
    ops
}

/// The words of an empty page.
pub const NO_STRIPS: &str = "No terminal strips yet.";

/// A `connection_points` page's style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Table,
    Graphic,
}

/// The style of `page` (registry `terminal_block.plan.style`: page, project, built-in `table`).
pub fn style_of(doc: &Document, page: PageId) -> Style {
    match ecad_model::registry::resolve(doc, &entries::STYLE, ecad_model::registry::Scope::page(page)).word() {
        entries::GRAPHIC => Style::Graphic,
        _ => Style::Table,
    }
}

/// Whether `page` is a `connection_points` page drawn in the graphic style.
pub fn is_graphic(doc: &Document, page: PageId) -> bool {
    crate::pages::generated::kind_of(doc, page) == Some(ecad_model::GenKind::TerminalBlocks) && style_of(doc, page) == Style::Graphic
}

/// The strip layout lengths, paper millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Geometry {
    pub pitch: f64,
    pub body: f64,
    pub lead: f64,
    pub band_y: f64,
    pub tagbox: f64,
    pub bar: f64,
    pub margin: f64,
    pub tag_scale: f64,
}

impl Default for Geometry {
    /// The built-ins.
    fn default() -> Self {
        let n = |e: &ecad_model::registry::Entry| match e.builtin() {
            ecad_model::registry::Value::Length(x) | ecad_model::registry::Value::Number(x) => x,
            _ => 0.0,
        };
        Geometry {
            pitch: n(&entries::PITCH),
            body: n(&entries::BODY),
            lead: n(&entries::LEAD),
            band_y: n(&entries::BAND_Y),
            tagbox: n(&entries::TAGBOX),
            bar: n(&entries::BAR),
            margin: n(&entries::MARGIN),
            tag_scale: n(&entries::TAG_SCALE),
        }
    }
}

impl Geometry {
    /// The project's values (the registry keeps each in its range).
    pub fn of(doc: &Document) -> Geometry {
        let n = |e: &ecad_model::registry::Entry| ecad_model::registry::resolve(doc, e, ecad_model::registry::Scope::project()).number();
        Geometry {
            pitch: n(&entries::PITCH),
            body: n(&entries::BODY),
            lead: n(&entries::LEAD),
            band_y: n(&entries::BAND_Y),
            tagbox: n(&entries::TAGBOX),
            bar: n(&entries::BAR),
            margin: n(&entries::MARGIN),
            tag_scale: n(&entries::TAG_SCALE),
        }
    }

    /// How far right of a terminal's middle a line steps from one clamp's side to the other's: just inside its edge.
    pub fn bar_step(&self) -> f64 {
        self.pitch / 2.0 - 0.8
    }

    /// The lanes a strip's wire bridges share in the band's lower half.
    pub fn bridge_lanes(&self) -> usize {
        ((self.body / 2.0 - 4.0) / JUMPER_BAR_LANE_MM).floor().max(1.0) as usize
    }

    /// The width of a gap column.
    fn gap_width(acc: Acc) -> f64 {
        match acc {
            Acc::EndStop => 3.0,
            Acc::EndPlate => 1.5,
            Acc::Partition => 2.0,
            Acc::StripLabel | Acc::Marker => 8.0,
        }
    }

    /// The width columns may take on a sheet `spec`: the drawing area less the tag box and the
    /// right margin (at least 1 mm).
    pub fn available(&self, spec: &SheetSpec) -> f64 {
        let area = f64::from(spec.width) - 2.0 * (MARGIN_MM + 5.0);
        (area - self.tagbox - TAG_GAP_MM - self.margin).max(1.0)
    }
}

/// The project's sheet (a page with no sheet of its own).
fn project_sheet(doc: &Document) -> SheetSpec {
    doc.settings().sheet()
}

/// One column of a strip's layout.
#[derive(Debug, Clone, Copy)]
pub enum Col<'a> {
    /// A plan row (one level of a position): its index in `StripData::rows`.
    Block(usize, &'a BlockRow),
    /// A gap accessory.
    Gap(Acc),
}

/// The columns of strip `s` in plan order with their widths, and the position blocks: (first
/// column, end column, width). A block is a position (all its levels) and the gap columns after
/// it; the gap columns before the first position belong to the first block. O(rows).
pub fn columns<'a>(s: &'a StripData, g: &Geometry) -> (Vec<(Col<'a>, f64)>, Vec<(usize, usize, f64)>) {
    let mut cols: Vec<(Col<'a>, f64)> = Vec::new();
    let mut blocks: Vec<(usize, usize, f64)> = Vec::new();
    let mut open: Option<(usize, f64, bool)> = None;
    for item in s.plan(true) {
        let (col, w, starts) = match item {
            PlanItem::Block(i, r) => (Col::Block(i, r), g.pitch, s.first_of_position(i)),
            PlanItem::Gap { acc, .. } => (Col::Gap(acc), Geometry::gap_width(acc), false),
        };
        let at = cols.len();
        match open.as_mut() {
            Some((_, width, has_block)) if !(starts && *has_block) => {
                *width += w;
                *has_block |= matches!(col, Col::Block(..));
            }
            _ => {
                if let Some((first, width, _)) = open.take() {
                    blocks.push((first, at, width));
                }
                open = Some((at, w, matches!(col, Col::Block(..))));
            }
        }
        cols.push((col, w));
    }
    if let Some((first, width, _)) = open {
        blocks.push((first, cols.len(), width));
    }
    (cols, blocks)
}

/// Sheets from block widths: (first block, end block) per sheet. A block is never split; a block
/// wider than `avail` gets a sheet of its own. At least one sheet. O(blocks).
pub fn paginate(widths: &[f64], avail: f64) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let (mut start, mut used) = (0, 0.0);
    for (i, w) in widths.iter().enumerate() {
        if i > start && used + w > avail + 1e-9 {
            out.push((start, i));
            start = i;
            used = 0.0;
        }
        used += w;
    }
    out.push((start, widths.len()));
    out
}

/// What is kept per strip.
#[derive(Debug, Clone, Default, PartialEq)]
struct Kept {
    /// Position block widths, in plan order.
    blocks: Vec<f64>,
    /// Sheets at the project's sheet.
    sheets: usize,
    cables: BTreeSet<CableId>,
    far: BTreeSet<DeviceId>,
}

impl Kept {
    fn of(s: &StripData, g: &Geometry, avail: f64) -> Kept {
        let (_, blocks) = columns(s, g);
        let blocks: Vec<f64> = blocks.into_iter().map(|(_, _, w)| w).collect();
        let sheets = paginate(&blocks, avail).len();
        let mut cables = BTreeSet::new();
        let mut far = BTreeSet::new();
        for r in &s.rows {
            for c in r.clamp(2) {
                if let Some((k, _)) = &c.cable {
                    cables.insert(*k);
                    far.extend(c.far);
                }
            }
            for c in r.clamp(1) {
                if let Some((k, _)) = &c.cable {
                    cables.insert(*k);
                }
            }
        }
        Kept { blocks, sheets, cables, far }
    }
}

/// What a transaction's effects name for the strip pages' redraw.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Named {
    /// A layout setting or display option (`strippage.*`) or the project's sheet changed.
    pub layout: bool,
    /// The project's `terminal_block.plan.style` changed.
    pub style: bool,
    /// Cables changed in place (their strips' box texts).
    pub cables: BTreeSet<CableId>,
    /// Devices changed in place or given a property (as far devices in a cable box).
    pub devices: BTreeSet<DeviceId>,
}

impl Named {
    /// What `effects` name.
    pub fn of(effects: &Effects<'_>) -> Named {
        let mut n = Named::default();
        for effect in effects {
            n.note(effect);
        }
        n
    }

    /// Note what one effect names.
    pub fn note(&mut self, effect: &Effect<'_>) {
        match effect {
            Effect::Prop { object: ObjectRef::Project, key, .. } if entries::is_layout_key(key.raw) => self.layout = true,
            Effect::Prop { object: ObjectRef::Project, key, .. } if key.raw == entries::STYLE.key => self.style = true,
            Effect::Settings { before, after } if before.sheet != after.sheet => self.layout = true,
            Effect::Cable { id, before: Some(_), after: Some(_) } => {
                self.cables.insert(*id);
            }
            // A far device's tag or description shows in the strip's rows.
            Effect::Prop { object: ObjectRef::Device(d), .. } | Effect::Device { id: d, before: Some(_), after: Some(_) } => {
                self.devices.insert(*d);
            }
            Effect::Prop { .. }
            | Effect::Settings { .. }
            | Effect::Cable { .. }
            | Effect::Device { .. }
            | Effect::Page { .. }
            | Effect::Layer { .. }
            | Effect::Item { .. }
            | Effect::DeviceDefinition { .. }
            | Effect::ConnectionPoint { .. }
            | Effect::Rep { .. }
            | Effect::Wire { .. }
            | Effect::Route { .. }
            | Effect::Definition { .. }
            | Effect::Version { .. }
            | Effect::Folder { .. }
            | Effect::Style { .. }
            | Effect::Standard { .. }
            | Effect::FieldRule { .. }
            | Effect::CheckChoice
            | Effect::BomOrder
            | Effect::Designation { .. }
            | Effect::Project { .. }
            | Effect::Aid { .. }
            | Effect::LoosePart { .. }
            | Effect::Enclosure { .. }
            | Effect::PanelItem { .. }
            | Effect::Underlay { .. }
            | Effect::Image { .. }
            | Effect::PlacedImage { .. }
            | Effect::DeviceLink { .. } => {}
        }
    }
}

/// The graphic pages' kept layout data, built from scratch after every commit.
#[derive(Debug, Clone, PartialEq)]
pub struct StripPages {
    kept: BTreeMap<DeviceId, Kept>,
    by_cable: BTreeMap<CableId, BTreeSet<DeviceId>>,
    by_far: BTreeMap<DeviceId, BTreeSet<DeviceId>>,
    pub geometry: Geometry,
    /// The column width of the project's sheet the kept counts are for.
    avail: f64,
    /// Every strip's sheets at the project's sheet.
    pub sheets_total: usize,
    /// The strips whose drawing the last update changed.
    pub last_changed: BTreeSet<DeviceId>,
    /// The last update changed the layout settings (every graphic page redraws).
    pub layout_changed: bool,
    /// The last update changed the project's `terminal_block.plan.style`.
    pub style_changed: bool,
}

impl Default for StripPages {
    fn default() -> Self {
        let geometry = Geometry::default();
        StripPages {
            kept: BTreeMap::new(),
            by_cable: BTreeMap::new(),
            by_far: BTreeMap::new(),
            avail: geometry.available(&SheetSpec::default()),
            geometry,
            sheets_total: 0,
            last_changed: BTreeSet::new(),
            layout_changed: false,
            style_changed: false,
        }
    }
}

fn index_add<K: Ord + Copy>(map: &mut BTreeMap<K, BTreeSet<DeviceId>>, keys: &BTreeSet<K>, c: DeviceId) {
    for k in keys {
        map.entry(*k).or_default().insert(c);
    }
}

impl StripPages {
    /// Every strip, from scratch (open, reload, first show).
    pub fn build(doc: &Document, strips: &Strips) -> StripPages {
        let geometry = Geometry::of(doc);
        let mut p = StripPages { avail: geometry.available(&project_sheet(doc)), geometry, ..StripPages::default() };
        for (c, s) in &strips.strips {
            p.add(*c, s);
        }
        p
    }

    fn add(&mut self, c: DeviceId, s: &StripData) {
        let k = Kept::of(s, &self.geometry, self.avail);
        self.sheets_total += k.sheets;
        index_add(&mut self.by_cable, &k.cables, c);
        index_add(&mut self.by_far, &k.far, c);
        self.kept.insert(c, k);
    }

    /// Build the kept data again from `strips` (just updated) on `doc`, the state after, and work
    /// out which strips' drawing changed from what the effects named (`named`, see the module).
    pub fn update(&mut self, doc: &Document, named: Named, strips: &Strips) {
        let rebuilt = StripPages::build(doc, strips);
        // A display option draws differently with the same geometry: what the effects named counts too.
        let layout_changed = named.layout || rebuilt.geometry != self.geometry || (rebuilt.avail - self.avail).abs() > 1e-9;
        let mut last_changed: BTreeSet<DeviceId> = if layout_changed { strips.strips.keys().copied().collect() } else { strips.last_changed.clone() };
        for k in &named.cables {
            for idx in [&self.by_cable, &rebuilt.by_cable] {
                last_changed.extend(idx.get(k).into_iter().flatten().copied());
            }
        }
        for d in &named.devices {
            for idx in [&self.by_far, &rebuilt.by_far] {
                last_changed.extend(idx.get(d).into_iter().flatten().copied());
            }
        }
        *self = StripPages { last_changed, layout_changed, style_changed: named.style, ..rebuilt };
    }

    /// Take the kept data of `rebuilt` (verify mode put right), keeping what the last update
    /// changed.
    pub(crate) fn adopt(&mut self, rebuilt: StripPages) {
        let (last_changed, layout_changed, style_changed) = (std::mem::take(&mut self.last_changed), self.layout_changed, self.style_changed);
        *self = StripPages { last_changed, layout_changed, style_changed, ..rebuilt };
    }

    /// The sheets of strip `c` at column width `avail`: kept at the project's sheet, else counted
    /// from the kept block widths (O(positions), for a page with a sheet of its own).
    fn sheets_of(&self, c: DeviceId, avail: f64) -> usize {
        match self.kept.get(&c) {
            None => 1,
            Some(k) if (avail - self.avail).abs() < 1e-9 => k.sheets,
            Some(k) => paginate(&k.blocks, avail).len(),
        }
    }
}

/// The column width of `page`'s sheet.
pub fn page_avail(doc: &Document, page: PageId, o: &ReportModels) -> f64 {
    o.strip_pages.geometry.available(&ecad_model::document::sheet::sheet_of(doc, page))
}

/// How many sheets a graphic `connection_points` page needs: each strip from a new sheet, its kept
/// count (O(strips) with no row walk at the project's sheet).
pub fn sheets(doc: &Document, page: PageId, o: &ReportModels) -> usize {
    let sp = &o.strip_pages;
    let avail = page_avail(doc, page, o);
    let n = match crate::pages::generated::strip_of(doc, page) {
        Some(c) => sp.sheets_of(c, avail),
        None if (avail - sp.avail).abs() < 1e-9 => sp.sheets_total,
        None => o.strips.strips.keys().map(|c| sp.sheets_of(*c, avail)).sum(),
    };
    n.max(1)
}

/// What sheet `i` of a graphic page shows: the strip (if any; `Err` when the page's `strip`
/// names no strip), its sheet within the strip and how many it has.
#[allow(clippy::result_unit_err)]
pub fn sheet_at<'o>(doc: &Document, page: PageId, o: &'o ReportModels, i: usize) -> Result<Option<(&'o StripData, usize, usize)>, ()> {
    let avail = page_avail(doc, page, o);
    let shown: Vec<&StripData> = match crate::pages::generated::strip_of(doc, page) {
        Some(c) => match o.strips.get(c) {
            Some(s) => vec![s],
            None => return Err(()),
        },
        None => o.sorted_strips(),
    };
    let mut left = i;
    for s in shown {
        let n = o.strip_pages.sheets_of(s.component, avail).max(1);
        if left < n {
            return Ok(Some((s, left, n)));
        }
        left -= n;
    }
    Ok(None)
}

/// A graphic sheet's title: its strip's tag and description and which of the strip's sheets it is,
/// `-X01 Interface (2/5)`. It stands for the page's own title, as a printed terminal plan is titled by its strip.
pub fn sheet_title(doc: &Document, page: PageId, o: &ReportModels, i: usize) -> Option<String> {
    let (s, j, n) = sheet_at(doc, page, o, i).ok().flatten()?;
    let mut t = s.tag.clone();
    if let Some(d) = s.description.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
        t.push(' ');
        t.push_str(d);
    }
    Some(format!("{t} ({}/{n})", j + 1))
}

/// What a graphic strip page shows besides the strip: each set for the project and changeable on one page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shows {
    /// Each cable's bar and box (`strippage.cable_box`, on by default).
    pub cable_box: bool,
    /// Each core lead's colour name (`strippage.core_colours`, on by default).
    pub core_colours: bool,
    /// The far device beyond each target: a box with its tag and place, one for neighbours going to the same device
    /// (`strippage.end_devices`, off by default).
    pub end_devices: bool,
}

/// What graphic strip page `page` shows: its own values, else the project's.
pub fn shows_of(doc: &Document, page: PageId) -> Shows {
    let on = |e| ecad_model::registry::resolve(doc, e, ecad_model::registry::Scope::page(page)).flag();
    Shows { cable_box: on(&entries::CABLE_BOX), core_colours: on(&entries::CORE_COLOURS), end_devices: on(&entries::END_DEVICES) }
}

/// Where wire `w`'s end at device `far` is drawn, as its place (`3/C1`): the first page in book order that draws
/// that end. `None` when it is not drawn, or the page has no grid there. Worked out as a sheet is drawn, for the leads
/// on it, so building the strips never pays for it.
pub fn far_place(doc: &Document, w: ecad_model::WireId, far: DeviceId, cx: &crate::reports::PageCx) -> Option<String> {
    let wire = doc.wires().get(&w)?;
    let ends = crate::reports::end_points(doc, w, cx);
    let (_, at) = wire.ends.iter().zip(ends).find(|(t, _)| doc.connection_points().get(t).and_then(|x| x.device()) == Some(far))?;
    let (page, at) = at?;
    let grid = ecad_model::document::sheet::Grid::of(doc, page);
    let place = ecad_model::connectivity::derive::place_on(&grid, cx.number(page)?, at)?;
    Some(place.text(doc.settings().reference_style()))
}

/// A far device's stored location as printed under a cable's arrow: its code and, when the location has one, its
/// description (`+JB1 Pump skid`). `None` when it stores none.
pub fn far_location(doc: &Document, at: &crate::locations::Located) -> Option<String> {
    use crate::locations::designations::Aspect;
    let code = at.value.as_deref().map(str::trim).filter(|c| !c.is_empty())?;
    let desc = at.key.as_deref().and_then(|k| crate::language::description(doc, Aspect::Location, k));
    Some(match desc.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
        Some(d) => format!("{code} {d}"),
        None => code.to_string(),
    })
}
